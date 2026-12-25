import { AD, COUNT_AD } from '~/graphql/operations'
import type { AdPosition, PlaceAds } from '~/utils/ads'

/** Which ad goes in a place, and how many times it was seen. */
export function useAds() {
  const api = useApi()

  /**
   * Asked together with the data of the page, so the ad is there from the
   * start and pushes nothing. Late or with an error: the page goes without it.
   */
  function adFor(position: AdPosition, workSlug?: string): Promise<PlaceAds | null> {
    const late = new Promise<null>(resolve => setTimeout(() => resolve(null), 1500))
    const ad = api.request<{ adPlace: PlaceAds }>(AD, { p: position, w: workSlug, a: isApp() }).then(d => d.adPlace, () => null)
    return Promise.race([ad, late])
  }

  function count(id: string, position: AdPosition, event: 'VIEW' | 'CLICK') {
    void api.request(COUNT_AD, { i: id, p: position, e: event }).catch(() => undefined)
  }

  return { adFor, count }
}
