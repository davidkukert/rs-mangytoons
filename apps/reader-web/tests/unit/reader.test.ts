import { describe, expect, it } from 'vitest'
import { clampMaxWidth, clampPage, clampZoom, effectiveLayout, keyToAction, pageImageStyle, pagesToPreload, parseSettings, spreadIndex, spreads, tapToAction } from '../../app/utils/reader'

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
    expect(pageImageStyle('vertical', 'screen', 150, 900).width).toBe('min(100%, 1350px)')
    expect(pageImageStyle('vertical', 'screen', 100).width).toBe('min(100%, 800px)')
    expect(pageImageStyle('horizontal', 'screen', 100).height).toBe('calc(100dvh * 1)')
    expect(pageImageStyle('paged', 'width', 200).width).toBe('calc(100vw * 2)')
  })

  it('keeps the whole page visible in "height" fit and splits the width for spreads', () => {
    expect(pageImageStyle('paged', 'height', 100)).toEqual({ height: 'calc(100dvh * 1)', width: 'auto', maxWidth: '100vw', objectFit: 'contain' })
    expect(pageImageStyle('double', 'height', 100).maxWidth).toBe('50vw')
    expect(pageImageStyle('double', 'width', 100).width).toBe('calc(50vw * 1)')
    expect(pageImageStyle('paged', 'height', 150).maxWidth).toBe('none')
  })
})

describe('double pages and new settings', () => {
  it('pairs pages after a single cover', () => {
    expect(spreads(0)).toEqual([])
    expect(spreads(1)).toEqual([[1]])
    expect(spreads(6)).toEqual([[1], [2, 3], [4, 5], [6]])
    expect(spreads(5)).toEqual([[1], [2, 3], [4, 5]])
    expect([1, 2, 3, 4, 5, 6].map(p => spreadIndex(p, 6))).toEqual([0, 1, 1, 2, 2, 3])
  })

  it('validates appearance, column width and auto-advance', () => {
    expect(parseSettings(null)).toMatchObject({ appearance: 'dark', maxWidth: 800, autoAdvance: false })
    expect(parseSettings('{"appearance":"neon","maxWidth":99999,"autoAdvance":"yes","mode":"double"}'))
      .toMatchObject({ appearance: 'dark', maxWidth: 1400, autoAdvance: false, mode: 'double' })
    expect(clampMaxWidth(10)).toBe(480)
  })
})
