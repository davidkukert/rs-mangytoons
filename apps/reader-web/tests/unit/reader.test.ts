import { describe, expect, it } from 'vitest'
import { clampMaxWidth, clampPage, clampZoom, effectiveLayout, keyToAction, pageImageStyle, pageSource, pagesToPreload, parseSettings, spreadIndex, spreads, tapToAction } from '../../app/utils/reader'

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

describe('page source', () => {
  const copies = [540, 720, 1080].map(width => ({ url: `w${width}`, width }))
  const page = { url: 'original', width: 1600, height: 2400, variants: copies }
  const phone = { w: 360, h: 780, dpr: 2 }
  const s = parseSettings(null)

  it('asks for the lightest file that fills the screen', () => {
    expect(pageSource(page, s, 'vertical', phone)).toBe('w720')
    expect(pageSource(page, s, 'vertical', { ...phone, dpr: 3 })).toBe('w1080')
    expect(pageSource(page, s, 'vertical', { w: 1920, h: 1080, dpr: 2 })).toBe('original')
    // the column has a widest size, and a whole page depends on the height
    expect(pageSource(page, s, 'vertical', { w: 1920, h: 1080, dpr: 1 })).toBe('w1080')
    expect(pageSource(page, s, 'paged', { w: 1920, h: 800, dpr: 1 })).toBe('w540')
    expect(pageSource(page, { ...s, fit: 'width' }, 'paged', { w: 1920, h: 800, dpr: 1 })).toBe('original')
  })

  it('saves data when asked, except with zoom', () => {
    const saver = parseSettings('{"saveData":true}')
    expect(saver.saveData).toBe(true)
    expect(pageSource(page, saver, 'vertical', { ...phone, dpr: 3 })).toBe('w720')
    expect(pageSource(page, { ...saver, zoom: 125 }, 'vertical', phone)).toBe('original')
    expect(pageSource(page, { ...s, fit: 'original' }, 'paged', phone)).toBe('original')
  })

  it('has only the original without copies', () => {
    expect(pageSource({ ...page, variants: [] }, s, 'vertical', phone)).toBe('original')
    expect(pageSource({ ...page, variants: undefined }, s, 'vertical', phone)).toBe('original')
  })
})

describe('page sizing', () => {
  const whole = 'calc(min(var(--page-w), var(--page-h) * var(--page-ratio)) * 1)'

  it('shows the whole page outside the vertical mode', () => {
    expect(pageImageStyle('paged', 'screen', 100)).toEqual({ width: whole, height: 'auto', maxWidth: 'none' })
    expect(pageImageStyle('horizontal', 'screen', 100).width).toBe(whole)
    expect(pageImageStyle('double', 'height', 100).width).toBe(whole)
    expect(pageImageStyle('paged', 'width', 200).width).toBe('calc(min(var(--page-w)) * 2)')
    expect(pageImageStyle('paged', 'original', 50).width).toBe('calc(var(--page-natural) * 0.5)')
  })

  it('caps the vertical column in every fit', () => {
    expect(pageImageStyle('vertical', 'screen', 100).width).toBe('min(var(--page-w), 800px)')
    expect(pageImageStyle('vertical', 'screen', 150, 900).width).toBe('min(var(--page-w), 1350px)')
    for (const fit of ['width', 'height', 'original'] as const) {
      expect(pageImageStyle('vertical', fit, 100, 640).width).toContain('min(var(--page-w), 640px')
    }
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
