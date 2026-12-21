import { describe, expect, it } from 'vitest'
import { groupByVolume, matchesChapter } from '../../app/utils/chapters'

const ch = (id: string, volumeId: string | null) => ({ id, volumeId })
const volumes = [{ id: 'v1', number: 1, title: 'O começo' }, { id: 'v2', number: 2, title: '' }]

describe('groupByVolume', () => {
  it('returns one unlabeled group without volumes', () => {
    expect(groupByVolume([ch('a', null), ch('b', null)], volumes)).toEqual([{ key: 'all', label: null, chapters: [ch('a', null), ch('b', null)] }])
    expect(groupByVolume([], volumes)).toEqual([])
  })

  it('groups consecutive chapters and keeps the order', () => {
    const groups = groupByVolume([ch('a', 'v1'), ch('b', 'v1'), ch('c', 'v2'), ch('d', null)], volumes)
    expect(groups.map(g => [g.label, g.chapters.map(c => c.id)])).toEqual([
      ['Volume 1 — O começo', ['a', 'b']],
      ['Volume 2', ['c']],
      ['Sem volume', ['d']],
    ])
    const desc = groupByVolume([ch('d', null), ch('c', 'v2'), ch('b', 'v1')], volumes)
    expect(desc.map(g => g.label)).toEqual(['Sem volume', 'Volume 2', 'Volume 1 — O começo'])
  })
})

describe('matchesChapter', () => {
  const c = (displayNumber: string, title = '') => ({ displayNumber, title })
  it('matches numbers exactly or with a decimal part', () => {
    expect(matchesChapter(c('12'), '12')).toBe(true)
    expect(matchesChapter(c('12.5'), '12')).toBe(true)
    expect(matchesChapter(c('12.5'), '12,5')).toBe(true)
    expect(matchesChapter(c('120'), '12')).toBe(false)
    expect(matchesChapter(c('1'), '')).toBe(true)
  })

  it('matches titles ignoring case and accents', () => {
    expect(matchesChapter(c('3', 'A Lâmina Desperta'), 'lamina')).toBe(true)
    expect(matchesChapter(c('3', 'A Lâmina Desperta'), 'dragão')).toBe(false)
  })
})
