import { createApiClient, type ApiClient } from '#web-core/api-client'
import { loadSession, saveSession, type StoredSession } from '#web-core/session-store'

let client: ApiClient | null = null

/** Current tokens, mirrored in localStorage. */
export function useTokens() {
  return useState<StoredSession | null>('tokens', () => (import.meta.client ? loadSession(localStorage) : null))
}

/** Shared GraphQL client with automatic token renewal. */
export function useApi(): ApiClient {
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
  return client
}
