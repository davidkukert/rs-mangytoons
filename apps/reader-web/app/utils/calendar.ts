import type { ScheduledChapter } from '~/graphql/types'

export interface CalendarDay { key: string, label: string, items: ScheduledChapter[] }

const key = (d: Date) => d.toLocaleDateString('sv')

/** The days when something comes out, in the time zone of the person. */
export function byDay(list: ScheduledChapter[], now = new Date()): CalendarDay[] {
  const today = key(now)
  const tomorrow = key(new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1))
  const days = new Map<string, CalendarDay>()
  for (const c of list) {
    const at = new Date(c.scheduledAt)
    const k = key(at)
    if (!days.has(k)) {
      const name = at.toLocaleDateString('pt-BR', { weekday: 'long', day: 'numeric', month: 'long' }).replace('-feira', '')
      const near = k === today ? 'Hoje, ' : k === tomorrow ? 'Amanhã, ' : ''
      days.set(k, { key: k, label: near ? near + name : name[0]!.toUpperCase() + name.slice(1), items: [] })
    }
    days.get(k)!.items.push(c)
  }
  return [...days.values()]
}

const time = (iso: string) => new Date(iso).toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' })
const shortDate = (iso: string) => new Date(iso).toLocaleDateString('pt-BR', { day: '2-digit', month: '2-digit' })

export function releaseLine(c: Pick<ScheduledChapter, 'displayNumber' | 'scheduledAt' | 'paid' | 'freeAt'>): string {
  const line = `Cap. ${c.displayNumber} · ${time(c.scheduledAt)}`
  if (!c.paid) return line
  return `${line} para assinantes${c.freeAt ? ` · ${shortDate(c.freeAt)} para todos` : ''}`
}

/** "hoje", "amanhã", "em 5 dias": by days of the calendar, not by hours. */
export function releaseIn(iso: string, now = new Date()): string {
  const day = (d: Date) => Date.UTC(d.getFullYear(), d.getMonth(), d.getDate())
  const days = Math.round((day(new Date(iso)) - day(now)) / 86_400_000)
  return new Intl.RelativeTimeFormat('pt-BR', { numeric: 'auto' }).format(Math.max(0, days), 'day')
}

/** "sexta, 25/12, às 18:00" */
export function releaseDate(iso: string): string {
  const day = new Date(iso).toLocaleDateString('pt-BR', { weekday: 'long' }).replace('-feira', '')
  return `${day}, ${shortDate(iso)}, às ${time(iso)}`
}
