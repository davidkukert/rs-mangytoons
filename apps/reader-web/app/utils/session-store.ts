/** Persistence of session tokens (ADR 0005: bearer tokens in localStorage). */

export interface StoredSession {
  accessToken: string
  refreshToken: string
  accessTokenExpiresAt: string
  refreshTokenExpiresAt: string
}

export const SESSION_KEY = 'mt.session'

export interface KeyValueStore {
  getItem(key: string): string | null
  setItem(key: string, value: string): void
  removeItem(key: string): void
}

export function loadSession(store: KeyValueStore, now = Date.now()): StoredSession | null {
  const raw = store.getItem(SESSION_KEY)
  if (!raw) return null
  try {
    const s = JSON.parse(raw) as StoredSession
    if (!s.accessToken || !s.refreshToken) return null
    if (Date.parse(s.refreshTokenExpiresAt) <= now) {
      store.removeItem(SESSION_KEY)
      return null
    }
    return s
  }
  catch {
    store.removeItem(SESSION_KEY)
    return null
  }
}

export function saveSession(store: KeyValueStore, s: StoredSession | null): void {
  if (s) store.setItem(SESSION_KEY, JSON.stringify(s))
  else store.removeItem(SESSION_KEY)
}

/** True when the access token is expired or about to expire. */
export function accessTokenStale(s: StoredSession, now = Date.now(), marginMs = 30_000): boolean {
  return Date.parse(s.accessTokenExpiresAt) - marginMs <= now
}
