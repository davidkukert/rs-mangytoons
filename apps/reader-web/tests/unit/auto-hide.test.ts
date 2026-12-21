import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { AutoHide } from '../../app/utils/auto-hide'

describe('AutoHide', () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => vi.useRealTimers())

  const make = () => {
    const changes: boolean[] = []
    const h = new AutoHide(v => changes.push(v), 3000)
    return { h, changes }
  }

  it('hides after the delay and shows again on activity', () => {
    const { h, changes } = make()
    h.show()
    vi.advanceTimersByTime(2999)
    expect(h.visible).toBe(true)
    vi.advanceTimersByTime(1)
    expect(h.visible).toBe(false)
    h.show()
    expect(changes).toEqual([false, true])
  })

  it('hides when scrolling forward, not on tiny or backward scrolls', () => {
    const { h } = make()
    h.scrolled(4)
    h.scrolled(-40)
    expect(h.visible).toBe(true)
    h.scrolled(40)
    expect(h.visible).toBe(false)
  })

  it('stays visible while pinned and resumes the countdown after', () => {
    const { h } = make()
    h.pin('focus', true)
    h.scrolled(100)
    h.hide()
    vi.advanceTimersByTime(10_000)
    expect(h.visible).toBe(true)
    h.pin('focus', false)
    vi.advanceTimersByTime(3000)
    expect(h.visible).toBe(false)
    h.pin('panel', true)
    expect(h.visible).toBe(true)
  })

  it('calls the timer globals unbound (browsers reject them as methods)', () => {
    const bound = vi.spyOn(globalThis, 'setTimeout').mockImplementation(function (this: unknown) {
      if (this !== undefined && this !== globalThis) throw new TypeError('Illegal invocation')
      return 0 as unknown as ReturnType<typeof setTimeout>
    } as typeof setTimeout)
    expect(() => new AutoHide(() => {}).show()).not.toThrow()
    bound.mockRestore()
  })

  it('toggles (tap on the center)', () => {
    const { h } = make()
    h.toggle()
    expect(h.visible).toBe(false)
    h.toggle()
    expect(h.visible).toBe(true)
  })
})
