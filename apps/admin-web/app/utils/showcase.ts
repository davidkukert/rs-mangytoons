/** Home page of the reader: highlights, collections and notices. */
import { fromLocalInput } from './schedule'

export const MAX_FEATURED = 10
export const MAX_COLLECTION_WORKS = 100

export interface ShowcaseWork {
  id: string
  title: string
  type: string
  publicationStatus: string
  cover: { url: string, width: number, height: number, variants: { url: string, width: number }[] } | null
}

export interface CollectionRow {
  id: string
  slug: string
  title: string
  description: string
  isPublished: boolean
  workCount: number
  /** who made the list it was copied from */
  credit: string | null
}
export interface CollectionFull extends CollectionRow {
  works: ShowcaseWork[]
}

export interface AnnouncementRow {
  id: string
  message: string
  tone: 'INFO' | 'WARNING'
  linkUrl: string | null
  linkLabel: string | null
  startsAt: string
  endsAt: string | null
}

export type AnnouncementState = 'active' | 'scheduled' | 'ended'
export function announcementState(a: Pick<AnnouncementRow, 'startsAt' | 'endsAt'>, now = Date.now()): AnnouncementState {
  if (a.endsAt && Date.parse(a.endsAt) <= now) return 'ended'
  return Date.parse(a.startsAt) > now ? 'scheduled' : 'active'
}

/** What readers see on the home page, said in one line. */
export function collectionNote(c: CollectionRow): string {
  const works = c.workCount === 1 ? '1 obra' : `${c.workCount} obras`
  return c.isPublished && !c.workCount ? `${works} · não aparece enquanto estiver vazia` : works
}

export interface AnnouncementForm {
  message: string
  tone: 'INFO' | 'WARNING'
  linkUrl: string
  linkLabel: string
  /** `datetime-local` values; empty: now / until ended by hand */
  startsAt: string
  endsAt: string
}

export type FormErrors = Partial<Record<keyof AnnouncementForm, string>>

/** The same rules as the API, checked before sending. */
export function announcementErrors(f: AnnouncementForm, now = new Date()): FormErrors {
  const out: FormErrors = {}
  if (!f.message.trim()) out.message = 'Escreva o aviso.'
  const url = f.linkUrl.trim()
  if (url) {
    if (!/^\/(?![/\\])\S*$/.test(url) && !/^https:\/\/[\p{L}\p{N}]\S*$/u.test(url)) out.linkUrl = 'Use um endereço do site (/catalogo) ou que comece com https://.'
    if (!f.linkLabel.trim()) out.linkLabel = 'Escreva o texto do link.'
  }
  const start = f.startsAt ? fromLocalInput(f.startsAt) : now
  const end = f.endsAt ? fromLocalInput(f.endsAt) : null
  if (!start) out.startsAt = 'Informe a data e a hora completas.'
  if (f.endsAt && !end) out.endsAt = 'Informe a data e a hora completas.'
  if (start && end && end <= start) out.endsAt = 'O fim precisa ser depois do início.'
  return out
}
