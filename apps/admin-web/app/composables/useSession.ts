import type { AuthPayload, AdminUser } from '~/graphql/types'
import { LOGIN, LOGOUT, ME } from '~/graphql/operations'
import { ApiError } from '#web-core/graphql'

/** Signed-in operator, permissions and authentication actions. */
export function useSession() {
  const api = useApi()
  const tokens = useTokens()
  const user = useState<AdminUser | null>('user', () => null)
  const ready = useState<boolean>('session-ready', () => false)
  /** still signed in here, but the server didn't answer who it is */
  const away = useState<boolean>('session-away', () => false)

  /** groups where the person can work now */
  const groups = computed(() => (user.value?.groups ?? []).filter(g => g.ready))
  /** 'group' is not one of the API: it opens the section of who works in a group */
  const permissions = computed(() => [...(user.value?.permissions ?? []), ...(groups.value.length ? ['group'] : [])])
  const signedIn = computed(() => !!tokens.value && !!user.value)
  const can = (p: string) => permissions.value.includes(p)

  async function init() {
    if (ready.value) return
    try {
      await recover()
    }
    catch {
      // the sign-in page explains, and tries again
    }
    finally {
      ready.value = true
    }
  }

  /** Loads the account of the stored tokens. */
  async function recover() {
    if (!tokens.value) return
    try {
      const d = await api.request<{ me: AdminUser | null }>(ME)
      user.value = d.me
      if (!d.me) persistTokens(null)
      away.value = false
    }
    catch (e) {
      away.value = !!tokens.value && e instanceof ApiError && e.isTransient
      throw e
    }
  }

  /** The account again, after something changed what it can do. */
  async function reload() {
    user.value = (await api.request<{ me: AdminUser | null }>(ME)).me
  }

  /** Signs in; accounts without `admin.access` or a group are rejected. */
  async function login(login: string, password: string, code?: string) {
    const d = await api.request<{ login: AuthPayload }>(LOGIN, { i: { login, password, code: code || null, device: useDeviceId() } }, { anonymous: true })
    const { user: u, ...t } = d.login
    persistTokens(t)
    if (!u.permissions.includes('admin.access') && !u.needsTwoFactor && !u.groups.some(g => g.ready)) {
      await logout()
      throw new ApiError('Esta conta não tem acesso ao painel.', { code: 'NO_ADMIN_ACCESS' })
    }
    user.value = u
    away.value = false
  }

  async function logout() {
    try {
      if (tokens.value) await api.request(LOGOUT)
    }
    catch {
      // discarded locally anyway
    }
    persistTokens(null)
    user.value = null
  }

  return { user, permissions, groups, signedIn, ready, away, can, init, recover, reload, login, logout }
}
