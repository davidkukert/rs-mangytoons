/** Reader preferences and pure helpers for the chapter viewer. */

export type ReaderMode = 'vertical' | 'horizontal' | 'paged'
export type ReaderDirection = 'ltr' | 'rtl'
export type ReaderFit = 'screen' | 'width' | 'height' | 'original'
export type WorkDirection = 'RTL' | 'LTR' | 'VERTICAL'

export interface ReaderSettings {
  /** `null` = follow the work's default. */
  mode: ReaderMode | null
  direction: ReaderDirection | null
  fit: ReaderFit
  zoom: number
  gap: boolean
}

export const ZOOM_MIN = 50
export const ZOOM_MAX = 300
export const ZOOM_STEP = 25

export const DEFAULT_SETTINGS: ReaderSettings = { mode: null, direction: null, fit: 'screen', zoom: 100, gap: false }

export function clampZoom(z: number): number {
  if (!Number.isFinite(z)) return 100
  return Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, Math.round(z)))
}

export function parseSettings(raw: string | null): ReaderSettings {
  if (!raw) return { ...DEFAULT_SETTINGS }
  try {
    const v = JSON.parse(raw) as Partial<ReaderSettings>
    const modes: (ReaderMode | null)[] = ['vertical', 'horizontal', 'paged', null]
    const dirs: (ReaderDirection | null)[] = ['ltr', 'rtl', null]
    const fits: ReaderFit[] = ['screen', 'width', 'height', 'original']
    return {
      mode: modes.includes(v.mode ?? null) ? v.mode ?? null : null,
      direction: dirs.includes(v.direction ?? null) ? v.direction ?? null : null,
      fit: fits.includes(v.fit as ReaderFit) ? v.fit as ReaderFit : 'screen',
      zoom: clampZoom(v.zoom ?? 100),
      gap: v.gap === true,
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
 * - screen: whole page visible (vertical: readable column)
 * - width: fill the viewport width; height: fill the viewport height
 * - original: natural size
 */
export function pageImageStyle(mode: ReaderMode, fit: ReaderFit, zoomPercent: number): Record<string, string> {
  const z = clampZoom(zoomPercent) / 100
  const fullHeight = { height: `calc(100dvh * ${z})`, width: 'auto', maxWidth: 'none' }
  switch (fit) {
    case 'original':
      return { width: 'auto', height: 'auto', maxWidth: 'none', zoom: String(z) }
    case 'height':
      return fullHeight
    case 'width':
      return { width: `calc(100vw * ${z})`, height: 'auto', maxWidth: 'none' }
    default:
      if (mode === 'vertical') return { width: `min(100%, ${Math.round(900 * z)}px)`, height: 'auto' }
      if (mode === 'horizontal') return fullHeight
      return { width: `calc(100vw * ${z})`, height: `calc(100dvh * ${z})`, maxWidth: 'none', objectFit: 'contain' }
  }
}
