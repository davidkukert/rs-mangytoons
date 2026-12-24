import type { ChapterRef, Image } from '~/graphql/types'
import { chapterLabel } from '#web-core/format'
import { groupByDay } from './library'

export interface NotificationItem {
  id: string
  kind: 'NEW_CHAPTER' | 'REPORT_RESOLVED' | 'COMMENT_REPLY' | 'NEW_LIST' | 'ACCESS_ENDING' | keyof typeof LIST_NOTICE | keyof typeof PROFILE_NOTICE | keyof typeof GROUP_NOTICE
  createdAt: string
  readAt: string | null
  chapter: (ChapterRef & { number: number }) | null
  work: { id: string, slug: string, title: string, cover: Image | null } | null
  list?: { id: string, title: string } | null
  /** the answered comment of the reader, and who answered */
  commentId?: string | null
  actor?: string | null
  /** the translation group it is about; `subject`: the work or chapter */
  group?: { name: string } | null
  subject?: string | null
  note?: string | null
}

/** What a moderator decided about a list of the reader. */
const LIST_NOTICE = {
  LIST_APPROVED: 'Aprovada pela moderação: sua lista está pública.',
  LIST_REFUSED: 'Não aprovada pela moderação: sua lista voltou a ser privada.',
  LIST_HIDDEN: 'Ocultada pela moderação: só você vê esta lista.',
  LIST_RESTORED: 'Restaurada pela moderação: sua lista está de volta.',
}

const PROFILE_NOTICE = {
  PROFILE_APPROVED: 'Aprovado pela moderação: sua página está pública.',
  PROFILE_REFUSED: 'Não aprovado pela moderação: sua página foi desligada.',
  PROFILE_HIDDEN: 'Ocultado pela moderação: só você vê sua página.',
  PROFILE_RESTORED: 'Restaurado pela moderação: sua página está de volta.',
}

/** What happened in a translation group of the reader. */
const GROUP_NOTICE = {
  GROUP_INVITE: 'Convidou você para o grupo de tradução. Responda no seu perfil.',
  GROUP_APPROVED: 'Capítulo aprovado',
  GROUP_RETURNED: 'Capítulo devolvido para ajustes',
  GROUP_WORK_ACCEPTED: 'Obra sugerida aceita',
  GROUP_WORK_REFUSED: 'Obra sugerida não aceita',
  GROUP_TAKEN_DOWN: 'Fora do ar por direitos autorais',
  GROUP_CREATED: 'O grupo que você pediu foi criado. Veja no seu perfil como começar',
  GROUP_REFUSED: 'Seu pedido de grupo não foi aceito',
}

/** The page its push message opens (`describe` in deliveries.rs); the others have no message. */
export function pushPath(n: NotificationItem): string | null {
  const place = n.list ? `/listas/${n.list.id}` : n.chapter && `/ler/${n.chapter.id}`
  switch (n.kind) {
    case 'NEW_CHAPTER':
    case 'NEW_LIST': return place
    case 'COMMENT_REPLY': return place && `${place}?comentario=${n.commentId}`
    case 'ACCESS_ENDING': return '/assinatura'
    default: return null
  }
}

/** New chapters of one work on the same day are one notice, and so are the answers to one comment; the others are one each. */
export interface NotificationGroup {
  key: string
  title: string
  cover: Image | null
  /** what the group says: the chapter, or how many there are */
  text: string
  /** page it opens: the first chapter still unread, in reading order (or simply the first), or the list */
  to: string
  unreadIds: string[]
  /** newest notice of the group */
  createdAt: string
}

function toGroup(items: NotificationItem[]): NotificationGroup {
  const n = items[0]!
  if (n.kind in PROFILE_NOTICE) {
    return { key: n.id, title: 'Seu perfil público', cover: null, text: PROFILE_NOTICE[n.kind as keyof typeof PROFILE_NOTICE], to: '/perfil#h-publico', unreadIds: n.readAt ? [] : [n.id], createdAt: n.createdAt }
  }
  if (n.kind in GROUP_NOTICE) {
    const refused = n.kind === 'GROUP_REFUSED'
    const said = [GROUP_NOTICE[n.kind as keyof typeof GROUP_NOTICE], refused ? '' : n.subject, n.note].filter(Boolean).join(': ')
    return { key: n.id, title: refused ? n.subject! : n.group!.name, cover: null, text: said, to: refused ? '/grupos/pedir' : '/perfil#h-grupos', unreadIds: n.readAt ? [] : [n.id], createdAt: n.createdAt }
  }
  if (n.kind === 'ACCESS_ENDING') {
    return { key: n.id, title: 'Sua assinatura', cover: null, text: 'O acesso termina em breve. Veja como continuar.', to: '/assinatura', unreadIds: n.readAt ? [] : [n.id], createdAt: n.createdAt }
  }
  if (n.kind === 'COMMENT_REPLY') {
    const answers = items.length === 1 ? `${n.actor ?? 'Alguém'} respondeu ao seu comentário` : `${items.length} respostas ao seu comentário`
    const place = n.list
      ? { title: n.list.title, cover: null, text: `${answers} na lista`, to: `/listas/${n.list.id}` }
      : { title: n.work!.title, cover: n.work!.cover, text: `${answers} · ${chapterLabel(n.chapter!)}`, to: `/ler/${n.chapter!.id}` }
    return { ...place, key: n.id, to: `${place.to}?comentario=${n.commentId}`, unreadIds: items.filter(i => !i.readAt).map(i => i.id), createdAt: n.createdAt }
  }
  if (n.list) {
    return { key: n.id, title: n.list.title, cover: null, text: n.kind === 'NEW_LIST' ? `${n.actor ?? 'Alguém que você segue'} publicou esta lista` : LIST_NOTICE[n.kind as keyof typeof LIST_NOTICE] ?? '', to: `/listas/${n.list.id}`, unreadIds: n.readAt ? [] : [n.id], createdAt: n.createdAt }
  }
  if (n.kind === 'REPORT_RESOLVED') {
    return { key: n.id, title: n.work!.title, cover: n.work!.cover, text: `Corrigido: ${chapterLabel(n.chapter!)}`, to: `/ler/${n.chapter!.id}`, unreadIds: n.readAt ? [] : [n.id], createdAt: n.createdAt }
  }
  const sorted = [...items].sort((a, b) => a.chapter!.number - b.chapter!.number)
  const unread = sorted.filter(i => !i.readAt)
  const first = sorted[0]!
  const last = sorted.at(-1)!
  return {
    key: n.id,
    title: first.work!.title,
    cover: first.work!.cover,
    text: sorted.length === 1
      ? chapterLabel(first.chapter!)
      : `${sorted.length} capítulos novos: ${first.chapter!.displayNumber} ${sorted.length === 2 ? 'e' : 'a'} ${last.chapter!.displayNumber}`,
    to: `/ler/${(unread[0] ?? first).chapter!.id}`,
    unreadIds: unread.map(i => i.id),
    createdAt: n.createdAt,
  }
}

/** Notices (newest first) by local day, then by work. */
export function groupNotifications(items: NotificationItem[], now = new Date()): { label: string, groups: NotificationGroup[] }[] {
  const shown = items.filter(i => i.list || i.kind in PROFILE_NOTICE || (i.kind in GROUP_NOTICE && (i.group || i.kind === 'GROUP_REFUSED')) || i.kind === 'ACCESS_ENDING' || (i.work && i.chapter))
  return groupByDay(shown, i => i.createdAt, now).map((day) => {
    const works = new Map<string, NotificationItem[]>()
    for (const i of day.items) {
      const key = i.kind === 'NEW_CHAPTER' ? i.work!.id : i.kind === 'COMMENT_REPLY' ? i.commentId! : i.id
      const list = works.get(key)
      if (list) list.push(i)
      else works.set(key, [i])
    }
    return { label: day.label, groups: [...works.values()].map(toGroup) }
  })
}
