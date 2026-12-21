/** Chapter list helpers for the work page. */

export interface VolumeRef { id: string, number: number, title: string }

export interface ChapterGroup<T> {
  key: string
  /** `null` when the work has no volumes (a flat list) */
  label: string | null
  chapters: T[]
}

/**
 * Groups consecutive chapters by volume, keeping the list order (ascending or
 * descending). Chapters without a volume form their own groups; when no
 * chapter has a volume the result is one unlabeled group.
 */
export function groupByVolume<T extends { volumeId: string | null }>(chapters: T[], volumes: VolumeRef[]): ChapterGroup<T>[] {
  if (!chapters.some(c => c.volumeId)) return chapters.length ? [{ key: 'all', label: null, chapters }] : []
  const byId = new Map(volumes.map(v => [v.id, v]))
  const groups: ChapterGroup<T>[] = []
  for (const c of chapters) {
    const key = c.volumeId ?? 'none'
    const last = groups.at(-1)
    if (last?.key === key) {
      last.chapters.push(c)
      continue
    }
    const v = c.volumeId ? byId.get(c.volumeId) : undefined
    const label = v ? (v.title ? `Volume ${v.number} — ${v.title}` : `Volume ${v.number}`) : 'Sem volume'
    groups.push({ key, label, chapters: [c] })
  }
  return groups
}

/**
 * Whether a chapter matches the "go to chapter" field: a number matches the
 * chapter number exactly or as a prefix of its display number ("12" finds
 * 12 and 12.5); text matches the title, ignoring case and accents.
 */
export function matchesChapter(c: { displayNumber: string, title: string }, query: string): boolean {
  const q = query.trim()
  if (!q) return true
  if (/^\d+([.,]\d+)?$/.test(q)) {
    const n = q.replace(',', '.')
    return c.displayNumber === n || c.displayNumber.startsWith(`${n}.`)
  }
  const fold = (s: string) => s.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase()
  return fold(c.title).includes(fold(q))
}
