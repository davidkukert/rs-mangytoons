import type { WatchSource } from 'vue'
import type { Connection } from '~/graphql/types'

/** A list that grows with "load more"; starts over when a source changes. */
export function useMore<T>(fetchPage: (after: string | null) => Promise<Connection<T>>, watch?: WatchSource[]) {
  const toast = useUiToast()
  const items = ref<T[]>([]) as Ref<T[]>
  const total = ref(0)
  const cursor = ref<string | null>(null)
  const hasMore = ref(false)
  let round = 0

  function take(c: Connection<T>) {
    total.value = c.totalCount
    cursor.value = c.pageInfo.endCursor
    hasMore.value = c.pageInfo.hasNextPage
  }
  const first = useAsync(async () => {
    const mine = ++round
    const c = await fetchPage(null)
    if (mine !== round) return true
    items.value = c.nodes
    take(c)
    return true
  }, { watch })

  const loadingMore = ref(false)
  async function loadMore() {
    const mine = round
    loadingMore.value = true
    try {
      const c = await fetchPage(cursor.value)
      if (mine !== round) return
      items.value.push(...c.nodes)
      take(c)
    }
    catch (e) {
      toast.push({ title: 'Não foi possível carregar mais', description: errorMessage(e), tone: 'danger' })
    }
    finally {
      loadingMore.value = false
    }
  }
  return { items, total, hasMore, loadMore, loadingMore, pending: first.pending, error: first.error, refresh: first.refresh }
}
