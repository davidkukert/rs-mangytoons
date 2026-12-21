/** Helpers for the discovery screens (home, catalog, cards). */

/** "New" window for the badge on work cards. */
export const NEW_CHAPTER_HOURS = 48

/** Whether `iso` falls within the last `hours` (future dates count as new). */
export function isRecent(iso: string | null | undefined, hours = NEW_CHAPTER_HOURS, now = Date.now()): boolean {
  if (!iso) return false
  const t = Date.parse(iso)
  return Number.isFinite(t) && now - t <= hours * 3_600_000
}

/** Reading progress between 0 and 1 (`null` without a valid page count). */
export function progressRatio(page: number | null | undefined, pageCount: number | null | undefined, completed = false): number | null {
  if (completed) return 1
  if (!page || !pageCount || pageCount <= 0) return null
  return Math.min(1, Math.max(0, page / pageCount))
}
