import type { AuthPayload, AdminUser } from '~/graphql/types'
import { LOGIN, LOGOUT, ME } from '~/graphql/operations'
import { ApiError } from '#web-core/graphql'

/** Signed-in operator, permissions and authentication actions. */
export function useSession() {
  const api = useApi()
  const tokens = useTokens()
  const user = useState<AdminUser | null>('user', () => null)
  const ready = useState<boolean>('session-ready', () => false)

  const permissions = computed(() => user.value?.permissions ?? [])
  const signedIn = computed(() => !!tokens.value && !!user.value)
  const can = (p: string) => permissions.value.includes(p)

  async function init() {
    if (ready.value) return
    try {
      if (tokens.value) {
        const d = await api.request<{ me: AdminUser | null }>(ME)
        user.value = d.me
        if (!d.me) persistTokens(null)
      }
    }
    catch {
      // API offline: stay signed out until it returns
    }
    finally {
      ready.value = true
    }
  }

  /** Signs in; accounts without `admin.access` are rejected. */
  async function login(login: string, password: string) {
    const d = await api.request<{ login: AuthPayload }>(LOGIN, { login, password }, { anonymous: true })
    const { user: u, ...t } = d.login
    persistTokens(t)
    if (!u.permissions.includes('admin.access')) {
      await logout()
      throw new ApiError('Esta conta não tem acesso ao painel.', { code: 'NO_ADMIN_ACCESS' })
    }
    user.value = u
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

  return { user, permissions, signedIn, ready, can, init, login, logout }
}
