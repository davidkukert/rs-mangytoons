import { describe, expect, it } from 'vitest'
import { dayLabel, groupByDay } from '../../app/utils/library'

const NOW = new Date(2026, 11, 21, 15, 0)
const at = (month: number, day: number, hour = 12, year = 2026) => new Date(year, month, day, hour).toISOString()

describe('library history', () => {
  it('labels days', () => {
    expect(dayLabel(at(11, 21, 1), NOW)).toBe('Hoje')
    expect(dayLabel(at(11, 20, 23), NOW)).toBe('Ontem')
    expect(dayLabel(at(11, 3), NOW)).toBe('3 de dezembro')
    expect(dayLabel(at(10, 30, 12, 2025), NOW)).toBe('30 de novembro de 2025')
  })

  it('groups consecutive entries by day', () => {
    const items = [at(11, 21, 14), at(11, 21, 9), at(11, 20), at(11, 3), at(11, 3, 8)]
    const groups = groupByDay(items, i => i, NOW)
    expect(groups.map(g => [g.label, g.items.length])).toEqual([['Hoje', 2], ['Ontem', 1], ['3 de dezembro', 2]])
  })
})
