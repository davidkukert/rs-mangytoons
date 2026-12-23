import { ApiError, executeGraphQL } from './graphql'
import { accessTokenStale, type StoredSession } from './session-store'

export interface ApiClientOptions {
  url: string
  getSession: () => StoredSession | null
  setSession: (s: StoredSession | null) => void
  /** Called when the session cannot be renewed (user must sign in again). */
  onSessionLost?: () => void
  /**
   * Reads the session as persisted now. Another tab may have renewed it (the
   * API rotates refresh tokens, so only one tab's renewal succeeds): before
   * renewing, and before giving up, the client adopts a newer session from
   * storage instead.
   */
  readStoredSession?: () => StoredSession | null
  fetchImpl?: typeof fetch
}

export interface RequestOptions {
  keepalive?: boolean
  signal?: AbortSignal
  /** For what is known to take longer than the usual limit. */
  timeoutMs?: number
  /** Send without the bearer token. */
  anonymous?: boolean
}

const REFRESH = `mutation Refresh($t: String!) {
  refreshToken(refreshToken: $t) { accessToken refreshToken accessTokenExpiresAt refreshTokenExpiresAt }
}`

/**
 * GraphQL client that attaches the access token and transparently renews it
 * (once, shared by concurrent requests) when it expires.
 */
export function createApiClient(opts: ApiClientOptions) {
  let refreshing: Promise<StoredSession | null> | null = null

  /** A session from storage that another tab renewed after `current`. */
  function renewedElsewhere(current: StoredSession): StoredSession | null {
    const stored = opts.readStoredSession?.()
    if (!stored || stored.refreshToken === current.refreshToken) return null
    opts.setSession(stored)
    return stored
  }

  function refresh(current: StoredSession): Promise<StoredSession | null> {
    const adopted = renewedElsewhere(current)
    if (adopted && !accessTokenStale(adopted)) return Promise.resolve(adopted)
    refreshing ??= executeGraphQL<{ refreshToken: StoredSession }>({
      url: opts.url,
      query: REFRESH,
      variables: { t: current.refreshToken },
      fetchImpl: opts.fetchImpl,
    })
      .then((d) => {
        opts.setSession(d.refreshToken)
        return d.refreshToken
      })
      .catch((e: unknown) => {
        // a transient failure keeps the session; anything else ends it,
        // unless another tab renewed it meanwhile
        if (e instanceof ApiError && e.isTransient) throw e
        const adopted = renewedElsewhere(current)
        if (adopted) return adopted
        opts.setSession(null)
        opts.onSessionLost?.()
        return null
      })
      .finally(() => {
        refreshing = null
      })
    return refreshing
  }

  async function request<T>(query: string, variables?: Record<string, unknown>, ro: RequestOptions = {}): Promise<T> {
    let session = ro.anonymous ? null : opts.getSession()
    if (session && accessTokenStale(session)) session = await refresh(session)
    const run = (s: StoredSession | null) =>
      executeGraphQL<T>({
        url: opts.url,
        query,
        variables,
        token: s?.accessToken,
        fetchImpl: opts.fetchImpl,
        keepalive: ro.keepalive,
        signal: ro.signal,
        timeoutMs: ro.timeoutMs,
      })
    try {
      return await run(session)
    }
    catch (e) {
      if (session && e instanceof ApiError && e.code === 'UNAUTHENTICATED' && e.reason) {
        const renewed = e.reason === 'TOKEN_EXPIRED' ? await refresh(session) : null
        if (!renewed && e.reason !== 'TOKEN_EXPIRED') {
          opts.setSession(null)
          opts.onSessionLost?.()
        }
        return run(renewed)
      }
      throw e
    }
  }

  /** A usable access token, for requests that are not GraphQL. */
  async function token(): Promise<string | null> {
    let session = opts.getSession()
    if (session && accessTokenStale(session)) session = await refresh(session)
    return session?.accessToken ?? null
  }

  return { request, token }
}

export type ApiClient = ReturnType<typeof createApiClient>
