import type { ReaderChapter } from '~/graphql/types'

export const KEEP_DAYS = 30
const DAY = 86_400_000

/** A chapter kept in this browser, without the images. */
export interface Download {
  id: string
  userId: string
  chapter: ReaderChapter
  size: number
  savedAt: number
}

/** A chapter waiting to be downloaded. */
export interface Waiting { id: string, label: string }

/** The line kept in the browser, if it is of this account. */
export function parseLine(raw: string | null, userId: string | undefined): Waiting[] {
  try {
    const d = JSON.parse(raw ?? 'null') as { userId?: string, items?: Waiting[] } | null
    if (!d || !userId || d.userId !== userId || !Array.isArray(d.items)) return []
    return d.items.filter(w => typeof w?.id === 'string' && typeof w.label === 'string')
  }
  catch {
    return []
  }
}

export const expiresAt = (d: Download) => d.savedAt + KEEP_DAYS * DAY
export const daysLeft = (d: Download, now = Date.now()) => Math.max(1, Math.ceil((expiresAt(d) - now) / DAY))

/** Kept too long, or of another account: to be deleted. */
export const isStale = (d: Download, userId: string, now = Date.now()) => d.userId !== userId || now >= expiresAt(d) || d.savedAt > now + DAY

/** The subscription, as last seen online, still goes on. */
export const accessOn = (until: string | null, now = Date.now()) => !!until && Date.parse(until) > now

export function fileSize(bytes: number): string {
  const mb = bytes / 1_048_576
  if (mb < 0.1) return 'menos de 0,1 MB'
  if (mb >= 1024) return `${(mb / 1024).toLocaleString('pt-BR', { maximumFractionDigits: 1 })} GB`
  return `${mb.toLocaleString('pt-BR', { maximumFractionDigits: mb < 10 ? 1 : 0 })} MB`
}

/** By work, in reading order. */
export function byWork(all: Download[]): { id: string, title: string, slug: string, items: Download[] }[] {
  const works = new Map<string, Download[]>()
  for (const d of all) works.set(d.chapter.work!.id, [...works.get(d.chapter.work!.id) ?? [], d])
  return [...works.values()].map((items) => {
    const { id, title, slug } = items[0]!.chapter.work!
    return { id, title, slug, items: items.sort((a, b) => a.chapter.displayNumber.localeCompare(b.chapter.displayNumber, 'pt-BR', { numeric: true })) }
  }).sort((a, b) => a.title.localeCompare(b.title, 'pt-BR'))
}
