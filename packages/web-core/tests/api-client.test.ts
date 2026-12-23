import { describe, expect, it, vi } from 'vitest'
import { createApiClient } from '../src/api-client'
import { ApiError, executeGraphQL, REQUEST_TIMEOUT_MS } from '../src/graphql'
import type { StoredSession } from '../src/session-store'

const future = (ms: number) => new Date(Date.now() + ms).toISOString()

function session(access: string, accessTtl = 600_000): StoredSession {
  return { accessToken: access, refreshToken: `r-${access}`, accessTokenExpiresAt: future(accessTtl), refreshTokenExpiresAt: future(86_400_000) }
}

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
}

interface Call { auth: string | null, query: string }

/** Fake API: `mta_ok` and refreshed tokens are valid; `mta_old` is expired. */
function fakeApi(opts: { refreshFails?: 'invalid' | 'network' } = {}) {
  const calls: Call[] = []
  const fetchImpl = vi.fn(async (_url: string | URL | Request, init?: RequestInit) => {
    const headers = init?.headers as Record<string, string>
    const body = JSON.parse(String(init?.body)) as { query: string, variables: Record<string, string> }
    const auth = headers.authorization ?? null
    calls.push({ auth, query: body.query })
    if (body.query.includes('refreshToken(')) {
      if (opts.refreshFails === 'network') throw new TypeError('offline')
      if (opts.refreshFails === 'invalid') {
        return json({ errors: [{ message: 'invalid', extensions: { code: 'UNAUTHENTICATED' } }] })
      }
      return json({ data: { refreshToken: session('mta_new') } })
    }
    if (auth === 'Bearer mta_old') {
      return json({ errors: [{ message: 'expired', extensions: { code: 'UNAUTHENTICATED', reason: 'TOKEN_EXPIRED' } }] }, 401)
    }
    return json({ data: { me: auth ? { id: auth } : null } })
  })
  return { calls, fetchImpl: fetchImpl as unknown as typeof fetch }
}

describe('executeGraphQL', () => {
  it('maps GraphQL errors and network failures', async () => {
    const fetchImpl = (async () => json({ errors: [{ message: 'bad', extensions: { code: 'BAD_USER_INPUT', fields: [{ field: 'email', message: 'inválido' }] } }] })) as unknown as typeof fetch
    const err = await executeGraphQL({ url: 'x', query: '{a}', fetchImpl }).catch(e => e as ApiError)
    expect(err).toBeInstanceOf(ApiError)
    expect(err.code).toBe('BAD_USER_INPUT')
    expect(err.fieldError('email')).toBe('inválido')
    expect(err.isTransient).toBe(false)

    const offline = (async () => {
      throw new TypeError('failed')
    }) as unknown as typeof fetch
    const net = await executeGraphQL({ url: 'x', query: '{a}', fetchImpl: offline }).catch(e => e as ApiError)
    expect(net.code).toBe('NETWORK_ERROR')
    expect(net.isTransient).toBe(true)

    const down = (async () => new Response('Bad gateway', { status: 502 })) as unknown as typeof fetch
    const unavailable = await executeGraphQL({ url: 'x', query: '{a}', fetchImpl: down }).catch(e => e as ApiError)
    expect(unavailable.code).toBe('SERVICE_UNAVAILABLE')
  })
})

describe('a connection that hangs', () => {
  /** Never answers, or stops in the middle; ends only when aborted. */
  const hung = (middle = false) => vi.fn((_url: unknown, init?: RequestInit) => {
    const ended = new Promise<never>((_, reject) => init!.signal!.addEventListener('abort', () => reject(new DOMException('aborted', 'AbortError'))))
    return middle ? Promise.resolve({ ok: true, status: 200, json: () => ended }) : ended
  }) as unknown as typeof fetch

  it('is given up, also in the middle of the answer', async () => {
    vi.useFakeTimers()
    try {
      for (const middle of [false, true]) {
        const err = executeGraphQL({ url: 'x', query: '{a}', fetchImpl: hung(middle) }).catch(e => e as ApiError)
        await vi.advanceTimersByTimeAsync(REQUEST_TIMEOUT_MS)
        expect(await err).toMatchObject({ code: 'TIMEOUT', isTransient: true })
      }
      const change = executeGraphQL({ url: 'x', query: 'mutation M { a }', fetchImpl: hung(), timeoutMs: 50 }).catch(e => e as ApiError)
      await vi.advanceTimersByTimeAsync(50)
      expect((await change as ApiError).message).toContain('antes de repetir')
      expect(vi.getTimerCount()).toBe(0)
    }
    finally {
      vi.useRealTimers()
    }
  })
  it('can still be cancelled by who asked', async () => {
    const c = new AbortController()
    const err = executeGraphQL({ url: 'x', query: '{a}', fetchImpl: hung(), signal: c.signal }).catch(e => e as ApiError)
    c.abort()
    expect((await err as ApiError).code).toBe('NETWORK_ERROR')
  })
  it('does not hold the renewal of the session, nor end it', async () => {
    vi.useFakeTimers()
    try {
      const setSession = vi.fn()
      const api = createApiClient({ url: 'x', getSession: () => session('mta_old', 0), setSession, fetchImpl: hung() })
      const both = Promise.all([api.request('{a}'), api.token()].map(p => p.catch(e => (e as ApiError).code)))
      await vi.advanceTimersByTimeAsync(REQUEST_TIMEOUT_MS)
      expect(await both).toEqual(['TIMEOUT', 'TIMEOUT'])
      expect(setSession).not.toHaveBeenCalled()
    }
    finally {
      vi.useRealTimers()
    }
  })
})

describe('createApiClient', () => {
  it('renews an expired token once and retries', async () => {
    const api = fakeApi()
    let stored: StoredSession | null = session('mta_old')
    const client = createApiClient({ url: 'x', getSession: () => stored, setSession: s => void (stored = s), fetchImpl: api.fetchImpl })
    const [a, b] = await Promise.all([
      client.request<{ me: { id: string } }>('{ me { id } }'),
      client.request<{ me: { id: string } }>('{ me { id } }'),
    ])
    expect(a.me.id).toBe('Bearer mta_new')
    expect(b.me.id).toBe('Bearer mta_new')
    expect(stored?.accessToken).toBe('mta_new')
    expect(api.calls.filter(c => c.query.includes('refreshToken(')).length).toBe(1)
  })

  it('refreshes proactively when the access token is about to expire', async () => {
    const api = fakeApi()
    let stored: StoredSession | null = session('mta_old', 5_000)
    const client = createApiClient({ url: 'x', getSession: () => stored, setSession: s => void (stored = s), fetchImpl: api.fetchImpl })
    await client.request('{ me { id } }')
    expect(api.calls.map(c => c.auth)).toEqual([null, 'Bearer mta_new'])
  })

  it('drops the session when refresh is rejected and continues anonymously', async () => {
    const api = fakeApi({ refreshFails: 'invalid' })
    let stored: StoredSession | null = session('mta_old')
    const lost = vi.fn()
    const client = createApiClient({ url: 'x', getSession: () => stored, setSession: s => void (stored = s), onSessionLost: lost, fetchImpl: api.fetchImpl })
    const d = await client.request<{ me: null }>('{ me { id } }')
    expect(d.me).toBeNull()
    expect(stored).toBeNull()
    expect(lost).toHaveBeenCalledOnce()
  })

  it('keeps the session when refresh fails because of the network', async () => {
    const api = fakeApi({ refreshFails: 'network' })
    let stored: StoredSession | null = session('mta_old')
    const client = createApiClient({ url: 'x', getSession: () => stored, setSession: s => void (stored = s), fetchImpl: api.fetchImpl })
    const err = await client.request('{ me { id } }').catch(e => e as ApiError)
    expect(err.code).toBe('NETWORK_ERROR')
    expect(stored?.accessToken).toBe('mta_old')
  })

  it('adopts a session another tab renewed instead of renewing again', async () => {
    const api = fakeApi()
    let stored: StoredSession | null = session('mta_old')
    const storage = session('mta_ok')
    const client = createApiClient({ url: 'x', getSession: () => stored, setSession: s => void (stored = s), readStoredSession: () => storage, fetchImpl: api.fetchImpl })
    const d = await client.request<{ me: { id: string } }>('{ me { id } }')
    expect(d.me.id).toBe('Bearer mta_ok')
    expect(stored?.accessToken).toBe('mta_ok')
    expect(api.calls.some(c => c.query.includes('refreshToken('))).toBe(false)
  })

  it('keeps the session when a rejected renewal lost the race to another tab', async () => {
    const api = fakeApi({ refreshFails: 'invalid' })
    let stored: StoredSession | null = session('mta_old')
    let storage: StoredSession | null = stored
    const lost = vi.fn()
    // the other tab writes its renewed session while this tab's request is in flight
    const fetchImpl = (async (url: string, init?: RequestInit) => {
      if (String(init?.body).includes('refreshToken(')) storage = session('mta_ok')
      return api.fetchImpl(url, init)
    }) as unknown as typeof fetch
    const client = createApiClient({ url: 'x', getSession: () => stored, setSession: s => void (stored = s), readStoredSession: () => storage, onSessionLost: lost, fetchImpl })
    const d = await client.request<{ me: { id: string } }>('{ me { id } }')
    expect(d.me.id).toBe('Bearer mta_ok')
    expect(stored?.accessToken).toBe('mta_ok')
    expect(lost).not.toHaveBeenCalled()
  })
})
