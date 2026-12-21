/** Helpers for the library screen. */

/** Statuses in the order of the filter chips, with the stats field of each. */
export const LIBRARY_FILTERS = [
  { status: 'READING', stat: 'reading' },
  { status: 'PLAN_TO_READ', stat: 'planToRead' },
  { status: 'COMPLETED', stat: 'completed' },
  { status: 'ON_HOLD', stat: 'onHold' },
  { status: 'DROPPED', stat: 'dropped' },
] as const

export const LIBRARY_SORTS = [
  { value: 'UPDATED_DESC', label: 'Atualizadas por você' },
  { value: 'LATEST_CHAPTER', label: 'Capítulo mais recente' },
  { value: 'TITLE_ASC', label: 'Título (A–Z)' },
] as const

function dayKey(d: Date): string {
  return `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`
}

/** "Hoje", "Ontem" or the date ("3 de dezembro", with the year when not this year). */
export function dayLabel(iso: string, now = new Date()): string {
  const d = new Date(iso)
  if (dayKey(d) === dayKey(now)) return 'Hoje'
  const yesterday = new Date(now)
  yesterday.setDate(now.getDate() - 1)
  if (dayKey(d) === dayKey(yesterday)) return 'Ontem'
  return d.toLocaleDateString('pt-BR', {
    day: 'numeric',
    month: 'long',
    ...(d.getFullYear() === now.getFullYear() ? {} : { year: 'numeric' }),
  })
}

/** Consecutive items grouped by local day (the input is newest first). */
export function groupByDay<T>(items: T[], at: (item: T) => string, now = new Date()): { label: string, items: T[] }[] {
  const groups: { label: string, items: T[] }[] = []
  for (const item of items) {
    const label = dayLabel(at(item), now)
    const last = groups.at(-1)
    if (last?.label === label) last.items.push(item)
    else groups.push({ label, items: [item] })
  }
  return groups
}
