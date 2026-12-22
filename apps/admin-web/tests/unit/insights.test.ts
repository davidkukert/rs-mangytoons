import { describe, expect, it } from 'vitest'
import { dropOffs, percent, type ChapterInsight } from '../../app/utils/insights'

const chapter = (id: string, stopped: number): ChapterInsight => ({ id, displayNumber: id, title: '', readers: 10, finished: 5, stopped })

describe('work insights', () => {
  it('rounds percentages and survives an empty total', () => {
    expect(percent(1, 3)).toBe(33)
    expect(percent(0, 0)).toBe(0)
    expect(percent(5, 5)).toBe(100)
  })

  it('lists where readers stopped, worst first', () => {
    const list = [chapter('1', 2), chapter('2', 0), chapter('3', 7), chapter('4', 1), chapter('5', 1)]
    expect(dropOffs(list).map(c => c.id)).toEqual(['3', '1', '4'])
    expect(dropOffs([chapter('1', 0)])).toEqual([])
  })
})
