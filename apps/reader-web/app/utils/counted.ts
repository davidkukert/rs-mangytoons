const KEY = 'mt.counted'

/**
 * True only the first time today. The site counts how many times a chapter is
 * read, never by whom: the browser itself keeps what already counted, and
 * forgets it on the next day.
 */
export function firstToday(what: string, store: Pick<Storage, 'getItem' | 'setItem'>, now = new Date()): boolean {
  const day = now.toLocaleDateString('sv')
  let seen: string[] = []
  try {
    const kept = JSON.parse(store.getItem(KEY) ?? 'null') as { day?: string, seen?: string[] } | null
    if (kept?.day === day && Array.isArray(kept.seen)) seen = kept.seen
  }
  catch { /* damaged: starts again */ }
  if (seen.includes(what)) return false
  store.setItem(KEY, JSON.stringify({ day, seen: [...seen, what] }))
  return true
}
