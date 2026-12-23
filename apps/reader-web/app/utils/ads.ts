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
