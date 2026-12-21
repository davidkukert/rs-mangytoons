import { describe, expect, it, vi } from 'vitest'
import { createApiClient } from '../../app/utils/api-client'
import { ApiError, executeGraphQL } from '../../app/utils/graphql'
import type { StoredSession } from '../../app/utils/session-store'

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
})
