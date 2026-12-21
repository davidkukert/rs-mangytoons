/** Numbers for the dashboard: period comparison and chart scale. */

export interface DayActivity { day: string, newUsers: number, chaptersPublished: number, activeReaders: number }

/** The API returns `2 × days` (oldest first): the period and the one before it. */
export function splitPeriods<T>(series: T[], days: number): { current: T[], previous: T[] } {
  return { current: series.slice(-days), previous: series.slice(-2 * days, -days) }
}

export function sum<T>(rows: T[], pick: (r: T) => number): number {
  return rows.reduce((t, r) => t + pick(r), 0)
}

export function mean<T>(rows: T[], pick: (r: T) => number): number {
  return rows.length ? sum(rows, pick) / rows.length : 0
}

export interface Delta {
  direction: 'up' | 'down' | 'flat'
  /** "+12%", "−3%", "novo" or "estável" */
  text: string
}

/** Change from the previous period (percent; "novo" when it was zero). */
export function delta(current: number, previous: number): Delta {
  if (current === previous) return { direction: 'flat', text: 'estável' }
  if (previous === 0) return { direction: 'up', text: 'novo' }
  const pct = Math.round(((current - previous) / previous) * 100)
  if (pct === 0) return { direction: 'flat', text: 'estável' }
  return pct > 0 ? { direction: 'up', text: `+${pct}%` } : { direction: 'down', text: `−${Math.abs(pct)}%` }
}

/** A round axis maximum (1, 2, 5 × 10ⁿ) at or above `value`; at least 4 so ticks stay whole. */
export function niceMax(value: number): number {
  if (value <= 4) return 4
  const exp = 10 ** Math.floor(Math.log10(value))
  const step = [1, 2, 5, 10].find(s => s * exp >= value)!
  return step * exp
}

/** "21/12" from "2026-12-21" (dates are UTC days from the API). */
export function shortDay(day: string): string {
  const [, m, d] = day.split('-')
  return `${d}/${m}`
}

/** "segunda, 21 de dezembro" for tooltips and tables. */
export function longDay(day: string): string {
  return new Date(`${day}T12:00:00Z`).toLocaleDateString('pt-BR', { weekday: 'long', day: 'numeric', month: 'long', timeZone: 'UTC' })
}
