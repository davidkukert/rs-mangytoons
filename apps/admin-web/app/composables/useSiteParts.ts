import { SITE_PARTS } from '~/graphql/operations'

export interface SiteParts {
  /** subscriptions, coins and paid chapters */
  sales: boolean
  donations: boolean
  /** the server has who takes the payments, for each one */
  canCharge: boolean
  canDonate: boolean
}

/** What is turned on in the site (null: not known yet). */
export function useSiteParts() {
  const parts = useState<SiteParts | null>('site-parts', () => null)
  const api = useApi()
  async function refresh() {
    parts.value = (await api.request<{ siteParts: SiteParts }>(SITE_PARTS)).siteParts
  }
  return { parts, refresh }
}
