import { describe, expect, it } from 'vitest'
import { smallestUrl, srcsetOf } from '../app/utils/images'

const cover = {
  url: 'https://media/o.png',
  width: 800,
  variants: [
    { url: 'https://media/o-w160.jpg', width: 160 },
    { url: 'https://media/o-w320.jpg', width: 320 },
    { url: 'https://media/o-w640.jpg', width: 640 },
  ],
}

describe('responsive images', () => {
  it('lists every copy and the original', () => {
    expect(srcsetOf(cover)).toBe(
      'https://media/o-w160.jpg 160w, https://media/o-w320.jpg 320w, https://media/o-w640.jpg 640w, https://media/o.png 800w',
    )
    expect(srcsetOf({ url: 'x', width: 100 })).toBeUndefined()
    expect(srcsetOf(null)).toBeUndefined()
  })

  it('picks the smallest copy that is wide enough', () => {
    expect(smallestUrl(cover)).toBe('https://media/o-w160.jpg')
    expect(smallestUrl(cover, 200)).toBe('https://media/o-w320.jpg')
    expect(smallestUrl(cover, 700)).toBe('https://media/o.png')
    expect(smallestUrl({ url: 'x', width: 100, variants: null })).toBe('x')
  })
})
