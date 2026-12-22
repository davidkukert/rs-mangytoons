import { PENDING_REPORTS } from '~/graphql/operations'

/**
 * What waits for someone, shown next to the menu items (by route). Refreshed
 * when the page changes, when the tab is visible again and after an action.
 */
export function usePendingCounts() {
  const api = useApi()
  const { can } = useSession()
  const counts = useState<Record<string, number>>('pending-counts', () => ({}))

  /** A failure keeps the last numbers: they are refreshed again soon. */
  async function refresh() {
    if (!can('reports.manage')) {
      counts.value = {}
      return
    }
    const d = await api.request<{ openReportCount: number }>(PENDING_REPORTS).catch(() => null)
    if (d) counts.value = { '/relatos': d.openReportCount }
  }
  return { counts, refresh }
}
