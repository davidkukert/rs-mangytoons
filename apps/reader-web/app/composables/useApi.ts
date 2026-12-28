import { createApiClient, type ApiClient } from '#web-core/api-client'
import { loadSession, saveSession, type StoredSession } from '#web-core/session-store'

let client: ApiClient | null = null

/** Current tokens, mirrored in localStorage. */
export function useTokens() {
  return useState<StoredSession | null>('tokens', () => (import.meta.client ? loadSession(localStorage) : null))
}

/** Shared GraphQL client with automatic token renewal. */
export function useApi(): ApiClient {
  // on the server, a client for each visit and never with an account
  if (import.meta.server) {
    const c = useRuntimeConfig()
    return createApiClient({ url: c.apiInternalUrl || c.public.apiUrl, getSession: () => null, setSession: () => undefined })
  }
  if (client) return client
  const config = useRuntimeConfig()
  const tokens = useTokens()
  const user = useState<unknown>('user')
  client = createApiClient({
    url: config.public.apiUrl,
    getSession: () => tokens.value,
    setSession: (s) => {
      tokens.value = s
      saveSession(localStorage, s)
    },
    // another tab may have renewed the session (rotation): reuse it
    readStoredSession: () => loadSession(localStorage),
    onSessionLost: () => {
      user.value = null
      localStorage.removeItem('mt.user')
    },
  })
  // prototype: the first answers may come in the page (see first-answers.ts)
  const asks = client.request
  const mine = client
  client = {
    ...mine,
    request: <T>(query: string, variables?: Record<string, unknown>, ro?: Parameters<ApiClient['request']>[2]) => {
      const given = tokens.value ? undefined : takeFirstAnswer<T>(query, variables)
      return given === undefined ? asks<T>(query, variables, ro) : Promise.resolve(given)
    },
  }
  return client
}
