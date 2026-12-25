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
export interface Banner { key: string, width: number, height: number }
export interface PlaceAds {
  ad: ServedAd | null
  network: { client: string, slot: string } | null
  /** of Adsterra; without a wide one, wide screens get the other */
  banner: { phone: Banner, wide: Banner | null } | null
}

/** The banner that fits. It can't be made smaller nor cut: without room in the
    whole screen, none. */
export function bannerFor(b: NonNullable<PlaceAds['banner']>, room: number, screen: number): Banner | null {
  const fits = b.wide && room >= b.wide.width ? b.wide : b.phone
  return fits.width <= screen ? fits : null
}

/** Address of the page of the banners; empty: the site has none. In phones with an
    old WebView, every frame could call the app: there, none. */
export function adsOrigin(): string {
  if (isApp() && typeof (window as { androidBridge?: { addEventListener?: unknown } }).androidBridge?.addEventListener !== 'function') return ''
  const v = document.querySelector<HTMLMetaElement>('meta[name="mt-ads"]')?.content ?? ''
  return /^https?:\/\//.test(v) ? v : ''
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
