import type { WatchSource } from 'vue'
import type { Connection } from '~/graphql/types'

/** Cursor-paginated list with "load more", reloaded when `watch` sources change. */
export function usePagedList<T>(fetchPage: (after: string | null) => Promise<Connection<T>>, watchSources: WatchSource[] = []) {
  const rows = ref<T[]>([]) as Ref<T[]>
  const total = ref(0)
  const cursor = ref<string | null>(null)
  const hasMore = ref(false)
  const loadingMore = ref(false)

  const state = useAsync(async () => {
    const c = await fetchPage(null)
    rows.value = c.nodes
    total.value = c.totalCount
    cursor.value = c.pageInfo.endCursor
    hasMore.value = c.pageInfo.hasNextPage
    return true
  }, { watch: watchSources })

  async function loadMore() {
    if (loadingMore.value || !hasMore.value) return
    loadingMore.value = true
    try {
      const c = await fetchPage(cursor.value)
      rows.value.push(...c.nodes)
      cursor.value = c.pageInfo.endCursor
      hasMore.value = c.pageInfo.hasNextPage
    }
    catch (e) {
      useToast().error(e)
    }
    finally {
      loadingMore.value = false
    }
  }

  return { rows, total, hasMore, loadingMore, loadMore, pending: state.pending, error: state.error, refresh: state.refresh }
}

/** A ref that follows `source` after the user stops typing. */
export function useDebounced(source: Ref<string>, ms = 300) {
  const out = ref(source.value.trim())
  let timer: ReturnType<typeof setTimeout> | undefined
  watch(source, (v) => {
    clearTimeout(timer)
    timer = setTimeout(() => (out.value = v.trim()), ms)
  })
  return out
}
