import { describe, expect, it } from 'vitest'
import { announcementErrors, announcementState, collectionNote, type AnnouncementForm } from '../../app/utils/showcase'

const form = (f: Partial<AnnouncementForm> = {}): AnnouncementForm => ({ message: 'Oi', tone: 'INFO', linkUrl: '', linkLabel: '', startsAt: '', endsAt: '', ...f })
const now = new Date(2026, 11, 22, 12, 0)

describe('announcements in the panel', () => {
  it('knows which ones readers see', () => {
    const at = Date.parse('2026-12-22T12:00:00Z')
    expect(announcementState({ startsAt: '2026-12-22T12:00:00Z', endsAt: null }, at)).toBe('active')
    expect(announcementState({ startsAt: '2026-12-22T12:01:00Z', endsAt: null }, at)).toBe('scheduled')
    expect(announcementState({ startsAt: '2026-12-22T10:00:00Z', endsAt: '2026-12-22T12:00:00Z' }, at)).toBe('ended')
  })

  it('checks the form like the API', () => {
    expect(announcementErrors(form(), now)).toEqual({})
    expect(announcementErrors(form({ message: ' ' }), now)).toHaveProperty('message')
    for (const linkUrl of ['/catalogo?ordem=POPULAR', '/', 'https://example.com']) {
      expect(announcementErrors(form({ linkUrl, linkLabel: 'Ver' }), now), linkUrl).toEqual({})
    }
    for (const linkUrl of ['javascript:alert(1)', '//evil.example', '/\\evil.example', 'http://example.com', 'catalogo', '/a b']) {
      expect(announcementErrors(form({ linkUrl, linkLabel: 'Ver' }), now), linkUrl).toHaveProperty('linkUrl')
    }
    expect(announcementErrors(form({ linkUrl: '/catalogo' }), now)).toHaveProperty('linkLabel')
    expect(announcementErrors(form({ endsAt: '2026-12-22T11:00' }), now)).toHaveProperty('endsAt')
    expect(announcementErrors(form({ startsAt: '2026-12-22T10:00', endsAt: '2026-12-22T11:00' }), now)).toEqual({})
  })
})

describe('collections in the panel', () => {
  it('warns about a published empty one', () => {
    const c = { id: '1', slug: 'a', title: 'A', description: '', isPublished: true, workCount: 0 }
    expect(collectionNote(c)).toContain('não aparece')
    expect(collectionNote({ ...c, workCount: 1 })).toBe('1 obra')
    expect(collectionNote({ ...c, isPublished: false })).toBe('0 obras')
  })
})
