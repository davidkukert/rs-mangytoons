import { SITE_PARTS } from '~/graphql/operations'
import type { SiteParts } from '~/graphql/types'

let asked: Promise<void> | undefined

/**
 * What the panel turned on: selling and donations. Until the answer comes, and
 * without one, both are off, so nothing appears just to go away.
 */
export function useSiteParts() {
  const parts = useState<SiteParts>('site-parts', () => ({ sales: false, donations: false, donationsTest: false, groups: false, groupRequests: false }))
  const known = useState('site-parts-known', () => false)
  const api = useApi()
  // on the server, a variable of the module would be of every visit
  if (import.meta.server) return { parts, known }
  asked ??= api.request<{ siteParts: SiteParts }>(SITE_PARTS, {}, { anonymous: true })
    .then((d) => {
      parts.value = d.siteParts
      known.value = true
    }, () => {
      // asked again by the next one who needs it
      asked = undefined
    })
  return { parts, known }
}
