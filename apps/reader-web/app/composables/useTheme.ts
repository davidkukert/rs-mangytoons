export type Theme = 'light' | 'dark' | 'sepia'
const KEY = 'mt.theme'
const THEMES: Theme[] = ['light', 'dark', 'sepia']

function initial(): Theme {
  const stored = localStorage.getItem(KEY) as Theme | null
  if (stored && THEMES.includes(stored)) return stored
  return window.matchMedia?.('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'
}

/** Light, dark and sepia themes, persisted per browser. */
export function useTheme() {
  const theme = useState<Theme>('theme', initial)

  function apply(t: Theme) {
    document.documentElement.dataset.theme = t
    document.querySelector('meta[name="theme-color"]')?.setAttribute('content', getComputedStyle(document.documentElement).getPropertyValue('--bg').trim())
  }

  function set(t: Theme) {
    theme.value = t
    localStorage.setItem(KEY, t)
    apply(t)
  }

  return { theme, themes: THEMES, set, apply }
}
