/** Panel theme: light, dark or the operating system's (default), per browser. */
export type AdminTheme = 'system' | 'light' | 'dark'

const KEY = 'mt.admin.theme'
export const ADMIN_THEMES: { value: AdminTheme, label: string }[] = [
  { value: 'system', label: 'Sistema' },
  { value: 'light', label: 'Claro' },
  { value: 'dark', label: 'Escuro' },
]

function stored(): AdminTheme {
  const v = localStorage.getItem(KEY)
  return v === 'light' || v === 'dark' ? v : 'system'
}

export function useAdminTheme() {
  const theme = useState<AdminTheme>('admin-theme', stored)

  function apply(t: AdminTheme = theme.value) {
    const root = document.documentElement
    // without data-theme the tokens follow the OS (light-dark())
    if (t === 'system') delete root.dataset.theme
    else root.dataset.theme = t
  }

  function set(t: AdminTheme) {
    theme.value = t
    if (t === 'system') localStorage.removeItem(KEY)
    else localStorage.setItem(KEY, t)
    apply(t)
  }

  return { theme, set, apply }
}
