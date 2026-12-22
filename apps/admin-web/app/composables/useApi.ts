import { createApiClient, type ApiClient } from '#web-core/api-client'
import { loadSession, saveSession, type StoredSession } from '#web-core/session-store'

// The panel keeps its own session, separate from the reader's.
const STORE = {
  getItem: (k: string) => localStorage.getItem(`admin.${k}`),
  setItem: (k: string, v: string) => localStorage.setItem(`admin.${k}`, v),
  removeItem: (k: string) => localStorage.removeItem(`admin.${k}`),
}

let client: ApiClient | null = null

export function useTokens() {
  return useState<StoredSession | null>('tokens', () => loadSession(STORE))
}

export function persistTokens(s: StoredSession | null) {
  useTokens().value = s
  saveSession(STORE, s)
}

/** Shared GraphQL client with automatic token renewal. */
export function useApi(): ApiClient {
  if (client) return client
  const config = useRuntimeConfig()
  const tokens = useTokens()
  client = createApiClient({
    url: config.public.apiUrl,
    getSession: () => tokens.value,
    setSession: s => persistTokens(s),
    // another tab may have renewed the session (rotation): reuse it
    readStoredSession: () => loadSession(STORE),
    onSessionLost: () => {
      useState('user').value = null
      void navigateTo('/entrar')
    },
  })
  return client
}
