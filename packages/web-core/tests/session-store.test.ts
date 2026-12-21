import { describe, expect, it } from 'vitest'
import { accessTokenStale, loadSession, saveSession } from '../src/session-store'
import { memoryStore } from './memory-store'

describe('session store', () => {
  it('drops expired or corrupt sessions', () => {
    const store = memoryStore()
    const now = Date.now()
    saveSession(store, { accessToken: 'a', refreshToken: 'r', accessTokenExpiresAt: new Date(now + 10_000).toISOString(), refreshTokenExpiresAt: new Date(now - 1).toISOString() })
    expect(loadSession(store)).toBeNull()
    expect(store.data.size).toBe(0)
    store.setItem('mt.session', '{oops')
    expect(loadSession(store)).toBeNull()
    const ok = { accessToken: 'a', refreshToken: 'r', accessTokenExpiresAt: new Date(now + 10_000).toISOString(), refreshTokenExpiresAt: new Date(now + 99_000).toISOString() }
    saveSession(store, ok)
    expect(loadSession(store)).toEqual(ok)
    expect(accessTokenStale(ok, now)).toBe(true)
    expect(accessTokenStale(ok, now - 60_000)).toBe(false)
  })
})
