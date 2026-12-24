import { describe, expect, it } from 'vitest'
import type { ScheduledChapter } from '../../app/graphql/types'
import { byDay, releaseDate, releaseIn, releaseLine } from '../../app/utils/calendar'

const at = (day: number, hour: number) => new Date(2026, 11, day, hour).toISOString()
const chapter = (day: number, hour: number, freeAt: string | null = null) =>
  ({ displayNumber: String(day), scheduledAt: at(day, hour), paid: !!freeAt, freeAt }) as ScheduledChapter

describe('calendar', () => {
  it('has the days with something, named from today', () => {
    const days = byDay([chapter(23, 18), chapter(23, 20), chapter(24, 0), chapter(26, 9)], new Date(2026, 11, 23, 15))
    expect(days.map(d => [d.label, d.items.length])).toEqual([
      ['Hoje, quarta, 23 de dezembro', 2],
      ['Amanhã, quinta, 24 de dezembro', 1],
      ['Sábado, 26 de dezembro', 1],
    ])
  })
  it('tells when subscribers read first', () => {
    expect(releaseLine(chapter(25, 18))).toBe('Cap. 25 · 18:00')
    expect(releaseLine(chapter(25, 18, at(30, 18)))).toBe('Cap. 25 · 18:00 para assinantes · 30/12 para todos')
    expect(releaseDate(at(25, 18))).toBe('sexta, 25/12, às 18:00')
  })
  it('counts days, not hours', () => {
    const night = new Date(2026, 11, 23, 22)
    expect([at(23, 23), at(24, 1), at(25, 2), at(28, 9)].map(d => releaseIn(d, night))).toEqual(['hoje', 'amanhã', 'depois de amanhã', 'em 5 dias'])
  })
})
