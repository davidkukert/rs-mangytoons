import { describe, expect, it } from 'vitest'
import { currentAnnouncement, parseDismissed, type Announcement } from '../../app/utils/announcements'

const now = Date.parse('2026-12-22T12:00:00Z')
const notice = (id: string, endsAt: string | null = null): Announcement => ({ id, message: id, tone: 'INFO', linkUrl: null, linkLabel: null, endsAt })

describe('announcements', () => {
  it('shows the first one still open', () => {
    const list = [notice('a', '2026-12-22T11:59:00Z'), notice('b'), notice('c', '2026-12-23T00:00:00Z')]
    expect(currentAnnouncement(list, [], now)?.id).toBe('b')
    expect(currentAnnouncement(list, ['b'], now)?.id).toBe('c')
    expect(currentAnnouncement(list, ['b', 'c'], now)).toBeNull()
  })

  it('survives a damaged saved list', () => {
    expect(parseDismissed(null)).toEqual([])
    expect(parseDismissed('{oops')).toEqual([])
    expect(parseDismissed('{"a":1}')).toEqual([])
    expect(parseDismissed('["a",1]')).toEqual(['a'])
  })
})
