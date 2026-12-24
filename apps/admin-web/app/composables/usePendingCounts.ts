import { PENDING_COUNTS } from '~/graphql/operations'

/**
 * What waits for someone, shown next to the menu items (by route) and in
 * the tabs of the page (by tab). Refreshed
 * when the page changes, when the tab is visible again and after an action.
 */
export function usePendingCounts() {
  const api = useApi()
  const { can } = useSession()
  const counts = useState<Record<string, number>>('pending-counts', () => ({}))

  /** A failure keeps the last numbers: they are refreshed again soon. */
  async function refresh() {
    const reports = can('reports.manage')
    const comments = can('comments.moderate')
    const claims = can('copyright.manage')
    const groups = can('groups.manage')
    if (!reports && !comments && !claims && !groups) {
      counts.value = {}
      return
    }
    const d = await api.request<{ openReportCount?: number, pendingCommentCount?: number, pendingListCount?: number, pendingProfileCount?: number, waitingClaimCount?: number, waitingFromGroups?: { chapters: number, suggestions: number, requests: number, reports: number } }>(PENDING_COUNTS, { reports, comments, claims, groups }).catch(() => null)
    if (!d) return
    const [relatos, comentarios, listas, perfis] = [d.openReportCount ?? 0, d.pendingCommentCount ?? 0, d.pendingListCount ?? 0, d.pendingProfileCount ?? 0]
    const sent = d.waitingFromGroups
    counts.value = { '/grupos': sent ? sent.chapters + sent.suggestions + sent.requests + sent.reports : 0, '/direitos-autorais': d.waitingClaimCount ?? 0, '/relatos': relatos + comentarios + listas + perfis, relatos, comentarios, listas, perfis }
  }
  return { counts, refresh }
}
