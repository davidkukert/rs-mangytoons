import { describe, expect, it } from 'vitest'
import { isRecent, progressRatio } from '../../app/utils/discovery'

describe('discovery helpers', () => {
  const now = Date.parse('2026-12-21T12:00:00Z')

  it('marks chapters from the last 48 hours as new', () => {
    expect(isRecent('2026-12-20T12:00:00Z', 48, now)).toBe(true)
    expect(isRecent('2026-12-19T12:00:00Z', 48, now)).toBe(true)
    expect(isRecent('2026-12-19T11:59:00Z', 48, now)).toBe(false)
    expect(isRecent('2026-12-22T00:00:00Z', 48, now)).toBe(true)
    expect(isRecent(null, 48, now)).toBe(false)
    expect(isRecent('not a date', 48, now)).toBe(false)
  })

  it('computes reading progress', () => {
    expect(progressRatio(3, 6)).toBe(0.5)
    expect(progressRatio(9, 6)).toBe(1)
    expect(progressRatio(2, 6, true)).toBe(1)
    expect(progressRatio(null, 6)).toBeNull()
    expect(progressRatio(2, 0)).toBeNull()
  })
})
