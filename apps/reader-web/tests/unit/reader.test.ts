import { describe, expect, it } from 'vitest'
import { clampPage, clampZoom, effectiveLayout, keyToAction, pageImageStyle, pagesToPreload, parseSettings, tapToAction } from '../../app/utils/reader'
import { accessTokenStale, loadSession, saveSession } from '../../app/utils/session-store'
import { chapterLabel, relativeTime } from '../../app/utils/format'
import { memoryStore } from './memory-store'

describe('reader helpers', () => {
  it('derives layout from the work unless the user chose one', () => {
    const s = parseSettings(null)
    expect(effectiveLayout(s, 'RTL')).toEqual({ mode: 'paged', direction: 'rtl' })
    expect(effectiveLayout(s, 'VERTICAL')).toEqual({ mode: 'vertical', direction: 'ltr' })
    expect(effectiveLayout({ ...s, mode: 'horizontal', direction: 'ltr' }, 'RTL')).toEqual({ mode: 'horizontal', direction: 'ltr' })
  })

  it('maps keys and taps according to direction', () => {
    expect(keyToAction('ArrowRight', 'ltr')).toBe('next')
    expect(keyToAction('ArrowRight', 'rtl')).toBe('prev')
    expect(keyToAction('ArrowLeft', 'rtl')).toBe('next')
    expect(keyToAction('x', 'ltr')).toBeNull()
    expect(tapToAction(0.9, 'ltr')).toBe('next')
    expect(tapToAction(0.1, 'rtl')).toBe('next')
    expect(tapToAction(0.5, 'rtl')).toBe('menu')
  })

  it('preloads a small window, never the whole chapter', () => {
    expect(pagesToPreload(1, 50)).toEqual([2, 3, 4])
    expect(pagesToPreload(10, 50)).toEqual([11, 12, 13, 9])
    expect(pagesToPreload(50, 50)).toEqual([49])
  })

  it('validates stored settings and bounds', () => {
    expect(parseSettings('{"mode":"bogus","zoom":999,"fit":"height"}')).toMatchObject({ mode: null, zoom: 300, fit: 'height' })
    expect(parseSettings('not json')).toMatchObject({ zoom: 100, fit: 'screen' })
    expect(clampZoom(10)).toBe(50)
    expect(clampPage(0, 10)).toBe(1)
    expect(clampPage(42, 10)).toBe(10)
  })
})

describe('page sizing', () => {
  it('fits the whole page on screen in paged mode and a column in vertical mode', () => {
    expect(pageImageStyle('paged', 'screen', 100)).toMatchObject({ objectFit: 'contain', height: 'calc(100dvh * 1)' })
    expect(pageImageStyle('vertical', 'screen', 150).width).toBe('min(100%, 1350px)')
    expect(pageImageStyle('horizontal', 'screen', 100).height).toBe('calc(100dvh * 1)')
    expect(pageImageStyle('paged', 'width', 200).width).toBe('calc(100vw * 2)')
  })
})

describe('session store', () => {
  it('drops expired or corrupt sessions', () => {
    const store = memoryStore()
    const now = Date.now()
    saveSession(store, { accessToken: 'a', refreshToken: 'r', accessTokenExpiresAt: new Date(now + 10_000).toISOString(), refreshTokenExpiresAt: new Date(now - 1).toISOString() })
    expect(loadSession(store)).toBeNull()
    expect(store.data.size).toBe(0)
    store.setItem('mt.session', '{oops')
    expect(loadSession(store)).toBeNull()
    const ok = { accessToken: 'a', refreshToken: 'r', accessTokenExpiresAt: new Date(now + 10_000).toISOString(), refreshTokenExpiresAt: new Date(now + 99_000).toISOString() }
    saveSession(store, ok)
    expect(loadSession(store)).toEqual(ok)
    expect(accessTokenStale(ok, now)).toBe(true)
    expect(accessTokenStale(ok, now - 60_000)).toBe(false)
  })
})

describe('format', () => {
  it('formats relative times and chapter labels', () => {
    const now = Date.parse('2026-12-21T12:00:00Z')
    expect(relativeTime('2026-12-20T12:00:00Z', now)).toBe('ontem')
    expect(relativeTime('2026-12-21T11:59:50Z', now)).toBe('agora')
    expect(chapterLabel({ displayNumber: '3', title: 'Capítulo 3' })).toBe('Capítulo 3')
    expect(chapterLabel({ displayNumber: '10.5', title: 'Extra' })).toBe('Cap. 10.5 — Extra')
  })
})
