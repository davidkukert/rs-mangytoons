/** Numbers of the "Estatísticas" page. */
import { toCsv } from './csv'

export interface StatsDay {
  /** of Brasília */
  day: string
  reads: number
  finishes: number
  visitorReads: number
  /** null for one work */
  newAccounts: number | null
  /** null for one work, or without the permission of subscriptions */
  subscriptions: { sold: number, ended: number, refunded: number } | null
}
export interface WorkStats { id: string, title: string, reads: number, finishes: number }
export interface ChapterStats extends WorkStats { workId: string, workTitle: string, displayNumber: string, stopped: number | null }
export interface SiteStats { days: StatsDay[], works: WorkStats[], chapters: ChapterStats[] }

/** Whole weeks, so that the chart of a year has no broken one. */
export const YEAR = 364
export const STATS_PERIODS = [7, 30, 90, YEAR]

/** Too many days for one column each become weeks, named by their first day. */
export function chartPoints(days: Pick<StatsDay, 'day' | 'reads'>[]): { day: string, value: number }[] {
  if (days.length <= 90) return days.map(d => ({ day: d.day, value: d.reads }))
  const weeks = []
  for (let i = days.length % 7; i < days.length; i += 7) {
    weeks.push({ day: days[i]!.day, value: days.slice(i, i + 7).reduce((t, d) => t + d.reads, 0) })
  }
  return weeks
}

export function daysCsv(days: StatsDay[]): string {
  const accounts = days.some(d => d.newAccounts !== null)
  const sales = days.some(d => d.subscriptions)
  return toCsv(
    ['Dia', 'Leituras', 'Terminadas', 'Leituras sem conta', ...(accounts ? ['Contas novas'] : []), ...(sales ? ['Assinaturas pagas', 'Assinaturas encerradas', 'Assinaturas devolvidas'] : [])],
    days.map(d => [
      d.day, d.reads, d.finishes, d.visitorReads, ...(accounts ? [d.newAccounts ?? 0] : []),
      ...(sales ? [d.subscriptions?.sold ?? 0, d.subscriptions?.ended ?? 0, d.subscriptions?.refunded ?? 0] : []),
    ]),
  )
}

export const worksCsv = (list: WorkStats[]) =>
  toCsv(['Obra', 'Leituras', 'Terminadas'], list.map(w => [w.title, w.reads, w.finishes]))

export function chaptersCsv(list: ChapterStats[]): string {
  const stopped = list.some(c => c.stopped !== null)
  return toCsv(
    ['Obra', 'Capítulo', 'Título', 'Leituras', 'Terminadas', ...(stopped ? ['Pararam aqui'] : [])],
    list.map(c => [c.workTitle, c.displayNumber, c.title, c.reads, c.finishes, ...(stopped ? [c.stopped ?? 0] : [])]),
  )
}
