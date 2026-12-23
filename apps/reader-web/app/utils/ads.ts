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
export interface PlaceAds { ad: ServedAd | null, network: { client: string, slot: string } | null }

/**
 * Pages that may load the ad network, and so run its code: never signing in,
 * the account, buying or reading. The same list as deploy/web/entrypoint.sh.
 */
export const isNetworkPage = (path: string) => /^\/(?:catalogo|obras\/[^/]+)?\/?$/.test(path)

/** A size that fits, known before the ad comes. */
export function networkSize(room: number): { width: number, height: number } {
  return room >= 728 ? { width: 728, height: 90 } : { width: Math.min(room, 320), height: 100 }
}
