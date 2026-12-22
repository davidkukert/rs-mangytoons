/** Problems reported by readers. */

export type ReportStatus = 'OPEN' | 'RESOLVED' | 'REJECTED'

export interface Report {
  id: string
  kind: string
  pageNumber: number | null
  details: string
  createdAt: string
  closedAt: string | null
}

export interface ReportedChapter {
  chapterId: string
  displayNumber: string
  title: string
  workId: string
  workTitle: string
  count: number
  lastReportedAt: string
  reports: Report[]
}

export const REPORT_KIND_LABEL: Record<string, string> = {
  MISSING_PAGE: 'Página faltando',
  WRONG_ORDER: 'Fora de ordem',
  UNREADABLE: 'Ilegível ou não abre',
  OTHER: 'Outro',
}

export interface Problem {
  key: string
  label: string
  /** how many readers said the same */
  count: number
  notes: { id: string, text: string, createdAt: string }[]
}

/** The same problem on the same page, told by several readers, is one line. */
export function problems(reports: readonly Report[]): Problem[] {
  const out = new Map<string, Problem>()
  for (const r of reports) {
    const key = `${r.kind}-${r.pageNumber ?? 0}`
    const where = r.pageNumber ? `página ${r.pageNumber}` : 'capítulo todo'
    const p = out.get(key) ?? { key, label: `${REPORT_KIND_LABEL[r.kind] ?? r.kind}, ${where}`, count: 0, notes: [] }
    p.count++
    if (r.details) p.notes.push({ id: r.id, text: r.details, createdAt: r.createdAt })
    out.set(key, p)
  }
  return [...out.values()]
}
