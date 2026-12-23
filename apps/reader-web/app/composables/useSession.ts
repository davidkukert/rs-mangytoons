import type { AuthPayload, User } from '~/graphql/types'
import { LOGIN, LOGOUT, ME, REGISTER } from '~/graphql/operations'
import { ApiError } from '#web-core/graphql'
import { saveSession } from '#web-core/session-store'

/** The account as last seen, so that the app also opens offline. */
const LAST = 'mt.user'
/** The first screen waits this long for an account already seen here. */
const START_MS = 4000
function remember(u: User | null) {
  if (u) localStorage.setItem(LAST, JSON.stringify(u))
  else localStorage.removeItem(LAST)
}
function remembered(): User | null {
  try {
    return JSON.parse(localStorage.getItem(LAST) ?? 'null') as User | null
  }
  catch {
    return null
  }
}

/** Signed-in user and authentication actions. */
export function useSession() {
  const api = useApi()
  const tokens = useTokens()
  const user = useState<User | null>('user', () => null)
  const ready = useState<boolean>('session-ready', () => false)

  const signedIn = computed(() => !!tokens.value && !!user.value)

  function adopt(p: AuthPayload) {
    const { user: u, ...t } = p
    tokens.value = t
    saveSession(localStorage, t)
    user.value = u
    remember(u)
  }

  async function refreshUser() {
    const d = await api.request<{ me: User | null }>(ME)
    user.value = d.me
    remember(d.me)
    if (!d.me) clear()
  }

  /** Loads the user for stored tokens (once per app start). */
  async function init() {
    if (ready.value) return
    try {
      if (tokens.value) {
        const loading = refreshUser()
        const known = remembered()
        await (known ? Promise.race([loading, new Promise(r => setTimeout(r, START_MS))]) : loading)
        // a slow connection: goes on as the last account, and the answer still counts
        if (tokens.value && !user.value && known) {
          user.value = known
          loading.catch(() => undefined)
        }
      }
    }
    catch (e) {
      // offline: goes on as the last account, whose downloads are here
      if (tokens.value && e instanceof ApiError && e.isTransient) user.value = remembered()
    }
    finally {
      ready.value = true
    }
  }

  async function login(login: string, password: string, code?: string) {
    const d = await api.request<{ login: AuthPayload }>(LOGIN, { i: { login, password, code: code || null, device: useDeviceId() } }, { anonymous: true })
    adopt(d.login)
  }

  async function register(input: { email: string, username: string, displayName?: string, password: string }) {
    const d = await api.request<{ register: AuthPayload }>(REGISTER, { i: { ...input, device: useDeviceId() } }, { anonymous: true })
    adopt(d.register)
  }

  function clear() {
    tokens.value = null
    saveSession(localStorage, null)
    user.value = null
    remember(null)
  }

  async function logout() {
    try {
      await api.request(LOGOUT)
    }
    catch {
      // the local session is discarded anyway
    }
    // the next person here must not see them
    void dismissNotices()
    clear()
  }

  return { user, signedIn, ready, init, refreshUser, login, register, logout, clear }
}
