/** Concrete themes (what the page actually shows). */
export type Theme = 'light' | 'dark' | 'sepia'
/** What the reader chose: a theme, or follow the operating system. */
export type ThemePreference = Theme | 'system'

const KEY = 'mt.theme'
const THEMES: Theme[] = ['light', 'dark', 'sepia']
const PREFERENCES: ThemePreference[] = ['dark', 'light', 'sepia', 'system']
/** New visitors start in the dark theme (design direction, see plano-melhorias.md). */
const DEFAULT: ThemePreference = 'dark'

export const THEME_LABEL: Record<ThemePreference, string> = {
  light: 'Claro',
  dark: 'Escuro',
  sepia: 'Sépia',
  system: 'Sistema',
}

function stored(): ThemePreference {
  if (import.meta.server) return DEFAULT
  const value = localStorage.getItem(KEY) as ThemePreference | null
  return value && PREFERENCES.includes(value) ? value : DEFAULT
}

function systemTheme(): Theme {
  if (import.meta.server) return 'dark'
  return window.matchMedia?.('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'
}

/** Light, dark and sepia themes (or the OS preference), persisted per browser. */
export function useTheme() {
  const preference = useState<ThemePreference>('theme-preference', stored)
  const system = useState<Theme>('theme-system', systemTheme)
  const theme = computed<Theme>(() => (preference.value === 'system' ? system.value : preference.value))
  /** temporary theme of one screen (the chapter viewer), not saved */
  const overridden = useState<ThemePreference | null>('theme-override', () => null)

  function apply(preferred: ThemePreference = preference.value) {
    const p = overridden.value ?? preferred
    const root = document.documentElement
    // without data-theme the tokens follow the OS (light-dark())
    if (p === 'system') delete root.dataset.theme
    else root.dataset.theme = p
    // the resolved background (tokens use light-dark(), so --bg itself is not a plain color)
    document.querySelector('meta[name="theme-color"]')?.setAttribute('content', getComputedStyle(root).backgroundColor)
    // the clock and the buttons of the phone, readable over the page
    const shown = p === 'system' ? systemTheme() : p
    if (isApp()) systemBars('setStyle', { style: shown === 'dark' ? 'DARK' : 'LIGHT' })
  }

  function set(p: ThemePreference) {
    preference.value = p
    localStorage.setItem(KEY, p)
    apply(p)
  }

  /** Keeps "system" in sync with OS changes (call once, from the plugin). */
  function watchSystem() {
    window.matchMedia?.('(prefers-color-scheme: dark)').addEventListener('change', () => {
      system.value = systemTheme()
      if (preference.value === 'system') apply('system')
    })
  }

  /** Shows `p` until called again with `null` (back to the saved preference). */
  function override(p: ThemePreference | null) {
    overridden.value = p
    apply()
  }

  return { theme, preference, themes: THEMES, preferences: PREFERENCES, set, apply, watchSystem, override }
}
