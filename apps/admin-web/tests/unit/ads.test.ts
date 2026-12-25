import { describe, expect, it } from 'vitest'
import { adDaysCsv, adErrors, adImageProblem, adState, byDay, byPosition, clickRate, formFromAd, networkErrors, sumOf, type AdDay, aadsUnit, aadsUnitError } from '../../app/utils/ads'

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

  it('checks the network', () => {
    const place = (source: 'OWN' | 'NETWORK', slot: string) => ({ position: 'HOME' as const, source, slot })
    expect(networkErrors({ enabled: false, client: '', places: [place('OWN', '')] })).toEqual({ places: {} })
    expect(networkErrors({ enabled: true, client: '', places: [] }).client).toBeTruthy()
    expect(networkErrors({ enabled: true, client: 'pub-1234567890123456', places: [] }).client).toBeTruthy()
    expect(networkErrors({ enabled: true, client: 'ca-pub-1234567890123456', places: [place('NETWORK', '')] }).places.HOME).toBeTruthy()
    expect(networkErrors({ enabled: true, client: 'ca-pub-1234567890123456', places: [place('NETWORK', '1234567890')] })).toEqual({ places: {} })
  })

  it('adds up the results', () => {
    const list: AdDay[] = [
      { day: '2027-01-01', position: 'HOME', views: 90, clicks: 1 },
      { day: '2027-01-01', position: 'WORK', views: 10, clicks: 0 },
      { day: '2027-01-02', position: 'HOME', views: 100, clicks: 2 },
    ]
    expect(byDay(list)).toEqual([{ day: '2027-01-01', views: 100, clicks: 1 }, { day: '2027-01-02', views: 100, clicks: 2 }])
    expect(byPosition(list)).toEqual([{ position: 'HOME', views: 190, clicks: 3 }, { position: 'WORK', views: 10, clicks: 0 }])
    expect(clickRate(sumOf(list))).toBe('1,5%')
    expect(clickRate(sumOf([]))).toBe('—')
    expect(adDaysCsv(list).split('\r\n')[1]).toBe('2027-01-01;Início;90;1')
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

describe('a-ads', () => {
  it('finds the number in the whole code', () => {
    expect(aadsUnit('<div id="frame"><iframe data-aa="2448856" src="//acceptable.a-ads.com/2448856/?size=Adaptive"></iframe></div>')).toBe('2448856')
    expect(aadsUnit(' 2448856 ')).toBe('2448856')
    expect(aadsUnit('  ')).toBeNull()
    expect(aadsUnit('abc')).toBe('abc')
  })
  it('asks for the unit before turning on', () => {
    const problem = (p: object) => aadsUnitError({ site: false, app: false, unit: '', places: [], ...p })
    expect(problem({})).toBeUndefined()
    expect(problem({ site: true })).toBeTruthy()
    expect(problem({ unit: 'abc' })).toBeTruthy()
    expect(problem({ app: true, unit: '2448856' })).toBeUndefined()
  })
})
