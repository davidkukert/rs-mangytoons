import { MARK_ALL_NOTIFICATIONS, MARK_NOTIFICATIONS, MY_NOTIFICATIONS, UNREAD_NOTIFICATIONS } from '~/graphql/operations'
import type { Connection } from '~/graphql/types'
import { groupNotifications, pushPath, type NotificationGroup, type NotificationItem } from '~/utils/notifications'

/** Number of unread notices of the signed-in user, shared by the whole app. */
export function useUnreadNotifications() {
  const api = useApi()
  const { user } = useSession()
  // tied to the account, so signing in as someone else never shows an old count
  const state = useState<{ user: string, count: number } | null>('notifications-unread', () => null)
  const count = computed(() => (state.value && state.value.user === user.value?.id ? state.value.count : 0))

  function set(value: number) {
    state.value = user.value ? { user: user.value.id, count: value } : null
  }

  /** Failures are ignored: the count is refreshed again soon. */
  async function refresh() {
    if (!user.value) return
    const id = user.value.id
    const d = await api.request<{ unreadNotificationCount: number }>(UNREAD_NOTIFICATIONS).catch(() => null)
    if (d && user.value?.id === id) set(d.unreadNotificationCount)
  }

  return { count, set, refresh }
}

/** A list of notices with paging and "mark as read". */
export function useNotificationFeed(first: number) {
  const api = useApi()
  const toast = useUiToast()
  const unread = useUnreadNotifications()
  /** bumped when everything is marked, so every list on screen follows */
  const allRead = useState('notifications-all-read', () => 0)

  const items = ref<NotificationItem[]>([])
  const cursor = ref<string | null>(null)
  const hasMore = ref(false)
  const days = computed(() => groupNotifications(items.value))

  async function fetchPage(after: string | null) {
    const d = await api.request<{ myNotifications: Connection<NotificationItem>, unreadNotificationCount: number }>(MY_NOTIFICATIONS, { first, after })
    cursor.value = d.myNotifications.pageInfo.endCursor
    hasMore.value = d.myNotifications.pageInfo.hasNextPage
    unread.set(d.unreadNotificationCount)
    return d.myNotifications.nodes
  }

  const list = useAsync(async () => {
    items.value = await fetchPage(null)
    return true
  }, { immediate: false })

  const loadingMore = ref(false)
  async function loadMore() {
    loadingMore.value = true
    try {
      items.value.push(...await fetchPage(cursor.value))
    }
    catch (e) {
      toast.push({ title: 'Não foi possível carregar mais', description: errorMessage(e), tone: 'danger' })
    }
    finally {
      loadingMore.value = false
    }
  }

  function setRead(ids?: string[]) {
    const now = new Date().toISOString()
    for (const i of items.value) {
      if (!i.readAt && (!ids || ids.includes(i.id))) i.readAt = now
    }
  }
  watch(allRead, () => setRead())

  /** Following a notice: runs in the background while the chapter opens. */
  async function markGroup(group: NotificationGroup) {
    const ids = group.unreadIds
    if (!ids.length) return
    void dismissNotices(items.value.filter(i => ids.includes(i.id)).map(pushPath).filter(p => p !== null))
    setRead(ids)
    unread.set(Math.max(0, unread.count.value - ids.length))
    // the API takes up to 100 ids at a time
    for (let i = 0; i < ids.length; i += 100) {
      await api.request(MARK_NOTIFICATIONS, { ids: ids.slice(i, i + 100) }).catch(() => undefined)
    }
    await unread.refresh()
  }

  const marking = ref(false)
  async function markAll() {
    marking.value = true
    try {
      await api.request(MARK_ALL_NOTIFICATIONS)
      void dismissNotices()
      allRead.value++
      unread.set(0)
    }
    catch (e) {
      toast.push({ title: 'Não foi possível marcar como lidas', description: errorMessage(e), tone: 'danger' })
    }
    finally {
      marking.value = false
    }
  }

  return { items, days, hasMore, list, loadMore, loadingMore, markGroup, markAll, marking, unreadCount: unread.count }
}
