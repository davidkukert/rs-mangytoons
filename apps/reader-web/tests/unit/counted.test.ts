import { describe, expect, it } from 'vitest'
import { firstToday } from '../../app/utils/counted'

function memory(initial?: string) {
  let v: string | null = initial ?? null
  return {
    getItem: () => v,
    setItem: (_: string, x: string) => {
      v = x
    },
  }
}

describe('firstToday', () => {
  const today = new Date(2027, 0, 5, 12)
  it('is true once a day for each thing', () => {
    const s = memory()
    expect(firstToday('a', s, today)).toBe(true)
    expect(firstToday('a', s, today)).toBe(false)
    expect(firstToday('b', s, today)).toBe(true)
    expect(firstToday('a', s, today)).toBe(false)
  })
  it('forgets on the next day', () => {
    const s = memory()
    firstToday('a', s, today)
    expect(firstToday('a', s, new Date(2027, 0, 6, 0, 1))).toBe(true)
    expect(s.getItem()).toBe('{"day":"2027-01-06","seen":["a"]}')
  })
  it('starts again when what was kept is damaged', () => {
    expect(firstToday('a', memory('{x'), today)).toBe(true)
    expect(firstToday('a', memory('{"day":"2027-01-05","seen":3}'), today)).toBe(true)
  })
})
