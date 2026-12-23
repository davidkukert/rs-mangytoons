import { describe, expect, it } from 'vitest'
import type { ReaderChapter } from '../../app/graphql/types'
import { accessOn, byWork, daysLeft, fileSize, isStale, parseLine, type Download } from '../../app/utils/downloads'

const DAY = 86_400_000
const now = Date.UTC(2026, 11, 22)
function download(id: string, work: string, number: string, savedAt = now): Download {
  return { id, userId: 'u', savedAt, size: 1, chapter: { id, displayNumber: number, title: '', work: { id: work, slug: work, title: work } } as unknown as ReaderChapter }
}

describe('downloads', () => {
  it('keep the line of the same account only', () => {
    const items = [{ id: 'a', label: 'Capítulo 1' }]
    const raw = JSON.stringify({ userId: 'u', items: [...items, { id: 1 }, null] })
    expect(parseLine(raw, 'u')).toEqual(items)
    for (const [r, u] of [[raw, 'other'], [raw, undefined], [null, 'u'], ['{', 'u'], ['{"userId":"u"}', 'u']] as const) expect(parseLine(r, u)).toEqual([])
  })
  it('last 30 days, for one account', () => {
    const d = download('a', 'w', '1')
    expect(isStale(d, 'u', now + 29 * DAY)).toBe(false)
    expect(daysLeft(d, now)).toBe(30)
    expect(daysLeft(d, now + 29.5 * DAY)).toBe(1)
    expect(isStale(d, 'u', now + 30 * DAY)).toBe(true)
    expect(isStale(d, 'other', now)).toBe(true)
    // the clock was put back
    expect(isStale(d, 'u', now - 2 * DAY)).toBe(true)
  })
  it('need a subscription that goes on', () => {
    expect(accessOn(null, now)).toBe(false)
    expect(accessOn(new Date(now + 1).toISOString(), now)).toBe(true)
    expect(accessOn(new Date(now).toISOString(), now)).toBe(false)
  })
  it('are grouped by work in reading order', () => {
    const groups = byWork([download('a', 'Zeta', '10'), download('b', 'Alfa', '1'), download('c', 'Zeta', '9.5')])
    expect(groups.map(g => [g.title, g.items.map(i => i.id)])).toEqual([['Alfa', ['b']], ['Zeta', ['c', 'a']]])
  })
  it('tell the space they take', () => {
    expect(fileSize(2000)).toBe('menos de 0,1 MB')
    expect(fileSize(1.55 * 1_048_576)).toBe('1,6 MB')
    expect(fileSize(120.4 * 1_048_576)).toBe('120 MB')
    expect(fileSize(1536 * 1_048_576)).toBe('1,5 GB')
  })
})
