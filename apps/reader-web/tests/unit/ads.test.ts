import { describe, expect, it } from 'vitest'
import { adBox } from '../../app/utils/ads'

describe('ads', () => {
  it('keeps the room of the image, within the limits', () => {
    const box = (width: number, height: number) => adBox({ url: '', width, height })
    expect(box(728, 90)).toEqual({ width: '970px', ratio: '728 / 90' })
    expect(box(970, 250)).toEqual({ width: '970px', ratio: '970 / 250' })
    expect(box(600, 300)).toEqual({ width: '500px', ratio: '600 / 300' })
    expect(box(640, 640)).toEqual({ width: '250px', ratio: '640 / 640' })
  })
})
