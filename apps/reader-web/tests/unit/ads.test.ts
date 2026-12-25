import { describe, expect, it } from 'vitest'
import { adBox, isNetworkPage, networkSize, bannerFor } from '../../app/utils/ads'

describe('ads', () => {
  it('keeps the room of the image, within the limits', () => {
    const box = (width: number, height: number) => adBox({ url: '', width, height })
    expect(box(728, 90)).toEqual({ width: '970px', ratio: '728 / 90' })
    expect(box(970, 250)).toEqual({ width: '970px', ratio: '970 / 250' })
    expect(box(600, 300)).toEqual({ width: '500px', ratio: '600 / 300' })
    expect(box(640, 640)).toEqual({ width: '250px', ratio: '640 / 640' })
  })

  it('lets the network only where it may be', () => {
    for (const p of ['/', '/catalogo', '/catalogo/', '/obras/cafe-na-lua']) expect(isNetworkPage(p), p).toBe(true)
    for (const p of ['/entrar', '/perfil', '/assinatura', '/ler/1', '/obras', '/obras/a/b', '/cadastro', '/downloads']) expect(isNetworkPage(p), p).toBe(false)
  })

  it('fits the network in the room', () => {
    expect(networkSize(970)).toEqual({ width: 728, height: 90 })
    expect(networkSize(600)).toEqual({ width: 320, height: 100 })
    expect(networkSize(288)).toEqual({ width: 288, height: 100 })
  })
})

it('takes the banner that fits, and none when the screen is too narrow', () => {
  const phone = { key: 'a', width: 320, height: 50 }
  const wide = { key: 'b', width: 728, height: 90 }
  expect(bannerFor({ phone, wide }, 900, 1280)).toBe(wide)
  expect(bannerFor({ phone, wide }, 600, 700)).toBe(phone)
  expect(bannerFor({ phone, wide: null }, 900, 1280)).toBe(phone)
  // over the margins of the page
  expect(bannerFor({ phone, wide }, 288, 320)).toBe(phone)
  expect(bannerFor({ phone, wide }, 280, 300)).toBeNull()
})
