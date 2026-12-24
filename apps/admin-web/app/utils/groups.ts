/** Groups that translate (scanlators), as the panel shows them. */
export type GroupStatus = 'ACTIVE' | 'SUSPENDED' | 'CLOSED'

export const GROUP_STATUS: Record<GroupStatus, { label: string, tone: 'ok' | 'danger' | 'neutral' }> = {
  ACTIVE: { label: 'Ativo', tone: 'ok' },
  SUSPENDED: { label: 'Suspenso', tone: 'danger' },
  CLOSED: { label: 'Encerrado', tone: 'neutral' },
}

export const MAX_LINKS = 6
export const MAX_CREDITS = 5

export interface GroupMember {
  userId: string
  username: string
  displayName: string
  role: 'LEADER' | 'MEMBER'
  /** null: hasn't answered the invitation */
  joinedAt: string | null
  shown: boolean
  twoFactor: boolean
}
export interface GroupWork { id: string, title: string, publicationStatus: string, cover: { url: string, width: number, height: number, variants?: { url: string, width: number }[] | null } | null }

export interface GroupLimits { trusted: boolean, maxMegabytes: number, usedMegabytes: number, maxChaptersDay: number, chaptersToday: number }
export interface ChapterReview {
  state: 'WAITING' | 'APPROVED' | 'RETURNED'
  note: string
  /** when the group wants it out */
  publishAt: string | null
  submittedAt: string
  submittedBy: string | null
  group: { id: string, name: string } | null
}
export interface WorkSuggestion {
  id: string
  title: string
  link: string | null
  note: string
  status: 'WAITING' | 'ACCEPTED' | 'REFUSED'
  answer: string
  workId: string | null
  createdAt: string
  group?: { id: string, name: string } | null
}

/** "850 MB", "5 GB", "1,2 GB" */
export function megabytes(n: number): string {
  return n < 1024 ? `${n} MB` : `${(n / 1024).toLocaleString('pt-BR', { maximumFractionDigits: 1 })} GB`
}

export interface GroupLink { label: string, url: string }
export interface GroupRow {
  id: string
  slug: string
  name: string
  status: GroupStatus
  workCount: number
  chapterCount: number
}
export interface GroupFull extends GroupRow {
  description: string
  links: GroupLink[]
  donationUrl: string | null
  statusNote: string | null
  /** for copyright, in a year */
  takedowns: number | null
  logo: { url: string, width: number, height: number } | null
}

/** What is wrong with an address a group sends its readers to. */
export function linkProblem(url: string): string {
  const u = url.trim()
  if (!u) return ''
  try {
    const p = new URL(u)
    if (p.protocol === 'https:' && p.hostname.includes('.') && !p.username && !p.port) return ''
  }
  catch { /* said below */ }
  return 'Use um endereço completo que comece com https://'
}

/** Chapters from one number to another, whatever the order they were typed. */
export function chaptersBetween<T extends { number: number }>(list: T[], from: string, to: string): T[] {
  const a = Number(from.replace(',', '.'))
  const b = to.trim() ? Number(to.replace(',', '.')) : a
  if (!from.trim() || Number.isNaN(a) || Number.isNaN(b)) return []
  return list.filter(c => c.number >= Math.min(a, b) && c.number <= Math.max(a, b))
}
