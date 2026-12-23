import { describe, expect, it } from 'vitest'
import { adErrors, adImageProblem, adState, formFromAd } from '../../app/utils/ads'

describe('ads', () => {
  it('says whether an ad is showing', () => {
    const now = Date.parse('2027-01-10T12:00:00Z')
    const ad = { isPaused: false, startsAt: '2027-01-01T00:00:00Z', endsAt: null }
    expect(adState(ad, now)).toBe('active')
    expect(adState({ ...ad, isPaused: true }, now)).toBe('paused')
    expect(adState({ ...ad, startsAt: '2027-02-01T00:00:00Z' }, now)).toBe('scheduled')
    expect(adState({ ...ad, isPaused: true, endsAt: '2027-01-09T00:00:00Z' }, now)).toBe('ended')
  })

  it('checks the form before sending', () => {
    expect(Object.keys(adErrors(formFromAd(null), false)).sort()).toEqual(['advertiser', 'altText', 'category', 'confirmsAllowed', 'image', 'linkUrl', 'positions'])
    const ok = { ...formFromAd(null), advertiser: 'Sol', category: 'BOOKS' as const, altText: 'Livros', linkUrl: 'https://example.com/a', positions: ['HOME' as const], confirmsAllowed: true }
    expect(adErrors(ok, true)).toEqual({})
    for (const linkUrl of ['http://example.com', '//example.com', 'javascript:alert(1)', 'https:///x']) expect(adErrors({ ...ok, linkUrl }, true).linkUrl).toBeTruthy()
    expect(adErrors({ ...ok, startsAt: '2027-01-02T10:00', endsAt: '2027-01-02T09:00' }, true).endsAt).toBeTruthy()
  })

  it('checks the images', () => {
    const png = { type: 'image/png', size: 1000 }
    expect(adImageProblem(false, png, 970, 250)).toBeNull()
    expect(adImageProblem(false, png, 600, 301)).toMatch('600 × 301')
    expect(adImageProblem(true, png, 300, 250)).toBeNull()
    expect(adImageProblem(true, png, 300, 600)).toBeTruthy()
    expect(adImageProblem(false, png, 2000, 100)).toBeTruthy()
    expect(adImageProblem(false, { type: 'image/gif', size: 1000 }, 970, 250)).toMatch('JPEG')
    expect(adImageProblem(false, { type: 'image/png', size: 600 * 1024 }, 970, 250)).toMatch('600 KB')
  })
})
