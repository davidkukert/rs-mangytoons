import type { ChapterRef, Image } from '~/graphql/types'
import { chapterLabel } from '#web-core/format'
import { groupByDay } from './library'

export interface NotificationItem {
  id: string
  kind: 'NEW_CHAPTER' | 'REPORT_RESOLVED'
  createdAt: string
  readAt: string | null
  chapter: (ChapterRef & { number: number }) | null
  work: { id: string, slug: string, title: string, cover: Image | null } | null
}

/** New chapters of one work on the same day are one notice; resolved reports are one each. */
export interface NotificationGroup {
  key: string
  work: NonNullable<NotificationItem['work']>
  /** what the group says: the chapter, or how many there are */
  text: string
  /** first chapter still unread, in reading order (or simply the first) */
  target: string
  unreadIds: string[]
  /** newest notice of the group */
  createdAt: string
}

function toGroup(items: NotificationItem[]): NotificationGroup {
  if (items[0]!.kind === 'REPORT_RESOLVED') {
    const n = items[0]!
    return { key: n.id, work: n.work!, text: `Corrigido: ${chapterLabel(n.chapter!)}`, target: n.chapter!.id, unreadIds: n.readAt ? [] : [n.id], createdAt: n.createdAt }
  }
  const sorted = [...items].sort((a, b) => a.chapter!.number - b.chapter!.number)
  const unread = sorted.filter(i => !i.readAt)
  const first = sorted[0]!
  const last = sorted.at(-1)!
  return {
    key: items[0]!.id,
    work: first.work!,
    text: sorted.length === 1
      ? chapterLabel(first.chapter!)
      : `${sorted.length} capítulos novos: ${first.chapter!.displayNumber} ${sorted.length === 2 ? 'e' : 'a'} ${last.chapter!.displayNumber}`,
    target: (unread[0] ?? first).chapter!.id,
    unreadIds: unread.map(i => i.id),
    createdAt: items[0]!.createdAt,
  }
}

/** Notices (newest first) by local day, then by work. */
export function groupNotifications(items: NotificationItem[], now = new Date()): { label: string, groups: NotificationGroup[] }[] {
  const shown = items.filter(i => i.work && i.chapter)
  return groupByDay(shown, i => i.createdAt, now).map((day) => {
    const works = new Map<string, NotificationItem[]>()
    for (const i of day.items) {
      const key = i.kind === 'REPORT_RESOLVED' ? i.id : i.work!.id
      const list = works.get(key)
      if (list) list.push(i)
      else works.set(key, [i])
    }
    return { label: day.label, groups: [...works.values()].map(toGroup) }
  })
}
