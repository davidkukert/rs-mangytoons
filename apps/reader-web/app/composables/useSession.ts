import type { AuthPayload, User } from '~/graphql/types'
import { LOGIN, LOGOUT, ME, REGISTER } from '~/graphql/operations'
import { saveSession } from '#web-core/session-store'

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
  }

  /** Loads the user for stored tokens (once per app start). */
  async function init() {
    if (ready.value) return
    try {
      if (tokens.value) {
        const d = await api.request<{ me: User | null }>(ME)
        user.value = d.me
        if (!d.me) clear()
      }
    }
    catch {
      // offline: keep tokens, the user stays signed out until the API returns
    }
    finally {
      ready.value = true
    }
  }

  async function login(login: string, password: string) {
    const d = await api.request<{ login: AuthPayload }>(LOGIN, { login, password }, { anonymous: true })
    adopt(d.login)
  }

  async function register(input: { email: string, username: string, displayName?: string, password: string }) {
    const d = await api.request<{ register: AuthPayload }>(REGISTER, { i: input }, { anonymous: true })
    adopt(d.register)
  }

  function clear() {
    tokens.value = null
    saveSession(localStorage, null)
    user.value = null
  }

  async function logout() {
    try {
      await api.request(LOGOUT)
    }
    catch {
      // the local session is discarded anyway
    }
    clear()
  }

  return { user, signedIn, ready, init, login, register, logout, clear }
}
