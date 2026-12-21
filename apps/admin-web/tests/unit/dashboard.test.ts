import { describe, expect, it } from 'vitest'
import { delta, mean, niceMax, shortDay, splitPeriods, sum } from '../../app/utils/dashboard'

describe('dashboard numbers', () => {
  it('splits the series into this period and the previous one', () => {
    const series = [1, 2, 3, 4, 5, 6]
    expect(splitPeriods(series, 3)).toEqual({ current: [4, 5, 6], previous: [1, 2, 3] })
    // a short series (new install) just has a shorter previous period
    expect(splitPeriods([1, 2, 3, 4], 3)).toEqual({ current: [2, 3, 4], previous: [1] })
    expect(sum([{ n: 2 }, { n: 3 }], r => r.n)).toBe(5)
    expect(mean([], () => 1)).toBe(0)
  })

  it('describes the change', () => {
    expect(delta(12, 10)).toEqual({ direction: 'up', text: '+20%' })
    expect(delta(5, 10)).toEqual({ direction: 'down', text: '−50%' })
    expect(delta(3, 0)).toEqual({ direction: 'up', text: 'novo' })
    expect(delta(0, 0)).toEqual({ direction: 'flat', text: 'estável' })
    expect(delta(1000, 1001)).toEqual({ direction: 'flat', text: 'estável' })
  })

  it('rounds the axis maximum', () => {
    expect([0, 3, 7, 12, 48, 51, 260, 999].map(niceMax)).toEqual([4, 4, 10, 20, 50, 100, 500, 1000])
    expect(shortDay('2026-12-01')).toBe('01/12')
  })
})
