/** Numbers of the "Desempenho" tab of a work. */

export interface ChapterInsight {
  id: string
  displayNumber: string
  title: string
  readers: number
  finished: number
  stopped: number
}

export interface WorkInsights {
  readers: number
  readersLast30Days: number
  viewCount: number
  favorites: number
  library: { total: number, reading: number, planToRead: number, completed: number, onHold: number, dropped: number }
  ratingCount: number
  ratingAverage: number | null
  /** ratings of each score, from 1 to 10 */
  ratingDistribution: number[]
  chapters: ChapterInsight[]
}

/** Whole percentage of `part` in `total` (0 without a total). */
export function percent(part: number, total: number): number {
  return total > 0 ? Math.round((part / total) * 100) : 0
}

/** The chapters where most readers stopped, worst first. */
export function dropOffs(chapters: ChapterInsight[], limit = 3): ChapterInsight[] {
  return chapters.filter(c => c.stopped > 0).sort((a, b) => b.stopped - a.stopped).slice(0, limit)
}
