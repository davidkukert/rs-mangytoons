/** Responsive images: the API returns resized copies of covers (`variants`). */

export interface ImageVariantSource { url: string, width: number }
export interface ImageSource {
  url: string
  width: number
  variants?: ImageVariantSource[] | null
}

/** `srcset` with every copy and the original; `undefined` when there are no copies. */
export function srcsetOf(image: ImageSource | null | undefined): string | undefined {
  if (!image?.variants?.length) return undefined
  return [...image.variants, { url: image.url, width: image.width }]
    .map(v => `${v.url} ${v.width}w`)
    .join(', ')
}

/**
 * URL of the smallest copy at least `minWidth` pixels wide (the original when
 * none is): thumbnails and blurred backdrops don't need the full image.
 */
export function smallestUrl(image: ImageSource, minWidth = 0): string {
  const fit = (image.variants ?? [])
    .filter(v => v.width >= minWidth && v.width < image.width)
    .sort((a, b) => a.width - b.width)[0]
  return fit?.url ?? image.url
}
