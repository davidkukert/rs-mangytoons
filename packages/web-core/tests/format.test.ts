import { describe, expect, it } from 'vitest'
import { chapterLabel, relativeTime } from '../src/format'

describe('format', () => {
  it('formats relative times and chapter labels', () => {
    const now = Date.parse('2026-12-21T12:00:00Z')
    expect(relativeTime('2026-12-20T12:00:00Z', now)).toBe('ontem')
    expect(relativeTime('2026-12-21T11:59:50Z', now)).toBe('agora')
    expect(chapterLabel({ displayNumber: '3', title: 'Capítulo 3' })).toBe('Capítulo 3')
    expect(chapterLabel({ displayNumber: '10.5', title: 'Extra' })).toBe('Cap. 10.5 — Extra')
  })
})
