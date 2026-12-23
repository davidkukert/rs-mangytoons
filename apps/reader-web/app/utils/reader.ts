/** Reader preferences and pure helpers for the chapter viewer. */
import type { Image } from '~/graphql/types'

export type ReaderMode = 'vertical' | 'horizontal' | 'paged' | 'double'
export type ReaderDirection = 'ltr' | 'rtl'
export type ReaderFit = 'screen' | 'width' | 'height' | 'original'
export type WorkDirection = 'RTL' | 'LTR' | 'VERTICAL'
/** Colors while reading: dark by default, whatever the site theme is. */
export type ReaderAppearance = 'dark' | 'light' | 'sepia' | 'site'

export interface ReaderSettings {
  /** `null` = follow the work's default. */
  mode: ReaderMode | null
  direction: ReaderDirection | null
  fit: ReaderFit
  zoom: number
  gap: boolean
  appearance: ReaderAppearance
  /** column width cap for vertical (webtoon) reading, in CSS pixels */
  maxWidth: number
  /** open the next chapter by itself a few seconds after the end */
  autoAdvance: boolean
  /** lighter pages, also in the downloads */
  saveData: boolean
}

export const ZOOM_MIN = 50
export const ZOOM_MAX = 300
export const ZOOM_STEP = 25

export const MAX_WIDTH_MIN = 480
export const MAX_WIDTH_MAX = 1400
export const MAX_WIDTH_STEP = 80

export const DEFAULT_SETTINGS: ReaderSettings = {
  mode: null, direction: null, fit: 'screen', zoom: 100, gap: false, appearance: 'dark', maxWidth: 800, autoAdvance: false, saveData: false,
}

export function clampMaxWidth(w: number): number {
  if (!Number.isFinite(w)) return DEFAULT_SETTINGS.maxWidth
  return Math.min(MAX_WIDTH_MAX, Math.max(MAX_WIDTH_MIN, Math.round(w)))
}

export function clampZoom(z: number): number {
  if (!Number.isFinite(z)) return 100
  return Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, Math.round(z)))
}

export function parseSettings(raw: string | null): ReaderSettings {
  if (!raw) return { ...DEFAULT_SETTINGS }
  try {
    const v = JSON.parse(raw) as Partial<ReaderSettings>
    const modes: (ReaderMode | null)[] = ['vertical', 'horizontal', 'paged', 'double', null]
    const looks: ReaderAppearance[] = ['dark', 'light', 'sepia', 'site']
    const dirs: (ReaderDirection | null)[] = ['ltr', 'rtl', null]
    const fits: ReaderFit[] = ['screen', 'width', 'height', 'original']
    return {
      mode: modes.includes(v.mode ?? null) ? v.mode ?? null : null,
      direction: dirs.includes(v.direction ?? null) ? v.direction ?? null : null,
      fit: fits.includes(v.fit as ReaderFit) ? v.fit as ReaderFit : 'screen',
      zoom: clampZoom(v.zoom ?? 100),
      gap: v.gap === true,
      appearance: looks.includes(v.appearance as ReaderAppearance) ? v.appearance as ReaderAppearance : 'dark',
      maxWidth: clampMaxWidth(v.maxWidth ?? DEFAULT_SETTINGS.maxWidth),
      autoAdvance: v.autoAdvance === true,
      saveData: v.saveData === true,
    }
  }
  catch {
    return { ...DEFAULT_SETTINGS }
  }
}

/** Effective mode/direction: user choice, else derived from the work. */
export function effectiveLayout(s: ReaderSettings, work: WorkDirection): { mode: ReaderMode, direction: ReaderDirection } {
  const mode = s.mode ?? (work === 'VERTICAL' ? 'vertical' : 'paged')
  const direction = s.direction ?? (work === 'RTL' ? 'rtl' : 'ltr')
  return { mode, direction }
}

export type NavAction = 'next' | 'prev' | 'first' | 'last' | null

/** Maps a key to a navigation action, honoring the reading direction. */
export function keyToAction(key: string, direction: ReaderDirection): NavAction {
  switch (key) {
    case 'ArrowRight':
      return direction === 'rtl' ? 'prev' : 'next'
    case 'ArrowLeft':
      return direction === 'rtl' ? 'next' : 'prev'
    case 'PageDown':
    case ' ':
      return 'next'
    case 'PageUp':
      return 'prev'
    case 'Home':
      return 'first'
    case 'End':
      return 'last'
    default:
      return null
  }
}

/** Maps a tap/click position (0..1 across the width) to an action. */
export function tapToAction(x: number, direction: ReaderDirection): NavAction | 'menu' {
  if (x > 0.35 && x < 0.65) return 'menu'
  const right = x >= 0.65
  return right === (direction === 'ltr') ? 'next' : 'prev'
}

/**
 * Page numbers (1-based) worth preloading around the current page: a few
 * ahead in reading order and one behind, never the whole chapter.
 */
export function pagesToPreload(current: number, total: number, ahead = 3, behind = 1): number[] {
  const out: number[] = []
  for (let p = current + 1; p <= Math.min(total, current + ahead); p++) out.push(p)
  for (let p = current - 1; p >= Math.max(1, current - behind); p--) out.push(p)
  return out
}

export function clampPage(page: number, total: number): number {
  if (!Number.isFinite(page) || total < 1) return 1
  return Math.min(total, Math.max(1, Math.trunc(page)))
}

/**
 * Inline size of a page image for a mode/fit/zoom combination.
 * - screen (automatic): vertical reads in a column up to `maxWidth`; the other
 *   modes show the whole page;
 * - height: the whole page in view (never cropped, on any screen);
 * - width: fill the available width;
 * - original: natural size.
 * The vertical column never gets wider than `maxWidth` at 100% zoom, whatever
 * the fit. The CSS variables come from the viewer (`--page-w`, `--page-h`: the
 * room for one page, scrollbars and top bar excluded) and from ReaderPage
 * (`--page-ratio`, `--page-natural`: the image itself).
 */
export function pageImageStyle(mode: ReaderMode, fit: ReaderFit, zoomPercent: number, maxWidth = DEFAULT_SETTINGS.maxWidth): Record<string, string> {
  const z = clampZoom(zoomPercent) / 100
  const cap = clampMaxWidth(maxWidth)
  const vertical = mode === 'vertical'
  const room = vertical ? `var(--page-w), ${cap}px` : 'var(--page-w)'
  const size = (width: string) => ({ width, height: 'auto', maxWidth: 'none' })
  switch (fit) {
    case 'original':
      return size(vertical ? `calc(min(${room}, var(--page-natural)) * ${z})` : `calc(var(--page-natural) * ${z})`)
    case 'width':
      return size(`calc(min(${room}) * ${z})`)
    case 'screen':
      if (vertical) return size(`min(var(--page-w), ${Math.round(cap * z)}px)`)
  }
  return size(`calc(min(${room}, var(--page-h) * var(--page-ratio)) * ${z})`)
}

/** Widest page asked for when saving data, in real pixels: text stays readable on a phone. */
export const SAVER_WIDTH = 720

/**
 * The lightest file that still looks sharp: one of the copies the API made, or
 * the original, which is always used with zoom or at natural size.
 * `room` is the screen for one page, in CSS pixels, and its density.
 */
export function pageSource(image: Image, s: Pick<ReaderSettings, 'fit' | 'zoom' | 'maxWidth' | 'saveData'>, mode: ReaderMode, room: { w: number, h: number, dpr: number }): string {
  if (s.zoom > 100 || s.fit === 'original' || !image.variants?.length) return image.url
  const whole = s.fit === 'height' || (s.fit === 'screen' && mode !== 'vertical')
  let css = mode === 'vertical' ? Math.min(room.w, s.maxWidth) : room.w
  if (whole) css = Math.min(css, room.h * image.width / image.height)
  let need = css * room.dpr * s.zoom / 100
  if (s.saveData) need = Math.min(need, SAVER_WIDTH)
  // on dense screens, a little short can't be told apart
  if (room.dpr >= 2) need *= 0.85
  return image.variants.find(v => v.width >= need)?.url ?? image.url
}

/**
 * Double-page spreads: the first page (the cover) alone, then pairs.
 * Returns 1-based page numbers in reading order.
 */
export function spreads(total: number): number[][] {
  const out: number[][] = []
  if (total < 1) return out
  out.push([1])
  for (let p = 2; p <= total; p += 2) out.push(p + 1 <= total ? [p, p + 1] : [p])
  return out
}

/** Index of the spread that shows `page`. */
export function spreadIndex(page: number, total: number): number {
  const p = clampPage(page, total)
  return p === 1 ? 0 : Math.floor(p / 2)
}

/** Keyboard shortcuts listed in the viewer's help panel. */
export const SHORTCUTS: { keys: string[], label: string }[] = [
  { keys: ['→', '←'], label: 'Próxima / anterior (segue a direção de leitura)' },
  { keys: ['Espaço', 'Page Down'], label: 'Avançar' },
  { keys: ['Page Up'], label: 'Voltar' },
  { keys: ['Home', 'End'], label: 'Primeira / última página' },
  { keys: ['M'], label: 'Mostrar ou ocultar a interface' },
  { keys: ['S'], label: 'Ajustes de leitura' },
  { keys: ['F'], label: 'Tela cheia' },
  { keys: ['+', '−'], label: 'Zoom' },
  { keys: ['?'], label: 'Esta ajuda' },
  { keys: ['Esc'], label: 'Fechar painéis' },
]
