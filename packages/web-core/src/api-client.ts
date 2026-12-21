import { ApiError, executeGraphQL } from './graphql'
import { accessTokenStale, type StoredSession } from './session-store'

export interface ApiClientOptions {
  url: string
  getSession: () => StoredSession | null
  setSession: (s: StoredSession | null) => void
  /** Called when the session cannot be renewed (user must sign in again). */
  onSessionLost?: () => void
  fetchImpl?: typeof fetch
}

export interface RequestOptions {
  keepalive?: boolean
  signal?: AbortSignal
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

  function refresh(current: StoredSession): Promise<StoredSession | null> {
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
        // a transient failure keeps the session; anything else ends it
        if (e instanceof ApiError && e.isTransient) throw e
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

  return { request }
}

export type ApiClient = ReturnType<typeof createApiClient>
