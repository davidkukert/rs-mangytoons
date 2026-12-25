import { isApp } from './native'

export type AdPosition = 'HOME' | 'CATALOG' | 'WORK' | 'CHAPTER_END'
export interface AdImage { url: string, width: number, height: number }
/** An ad sold by the site itself. */
export interface ServedAd {
  id: string
  altText: string
  linkUrl: string
  image: AdImage | null
  mobileImage: AdImage | null
}

const MAX_WIDTH = 970
const MAX_HEIGHT = 250
/** Its room on the page, known before the image comes: never bigger than this. */
export function adBox(i: AdImage): { width: string, ratio: string } {
  const width = Math.round(Math.min(MAX_WIDTH, (MAX_HEIGHT * i.width) / i.height))
  return { width: `${width}px`, ratio: `${i.width} / ${i.height}` }
}

/** What goes in a place. With both, the network's goes first, for who accepts it. */
export interface PlaceAds {
  ad: ServedAd | null
  network: { client: string, slot: string } | null
  /** of A-ADS */
  banner: { unit: string, phoneTall: boolean } | null
}

/** The size that fits. A banner can't be made smaller nor cut: without room in the
    whole screen, none. */
export function bannerSize(phoneTall: boolean, room: number, screen: number): { width: number, height: number } | null {
  if (room >= 728) return { width: 728, height: 90 }
  const phone = phoneTall ? { width: 300, height: 250 } : { width: 320, height: 50 }
  return phone.width <= screen ? phone : null
}

/** In phones with an old WebView, every frame could call the app: there, no banners. */
export function framesAreApart(): boolean {
  return !isApp() || typeof (window as { androidBridge?: { addEventListener?: unknown } }).androidBridge?.addEventListener === 'function'
}

/**
 * Pages that may load the ad network, and so run its code: never signing in,
 * the account, buying or reading. The same list as deploy/web/entrypoint.sh.
 */
export const isNetworkPage = (path: string) => /^\/(?:catalogo|obras\/[^/]+)?\/?$/.test(path)

/** A size that fits, known before the ad comes. */
export function networkSize(room: number): { width: number, height: number } {
  return room >= 728 ? { width: 728, height: 90 } : { width: Math.min(room, 320), height: 100 }
}
