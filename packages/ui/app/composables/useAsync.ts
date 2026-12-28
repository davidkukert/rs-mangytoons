import type { WatchSource } from 'vue'

/**
 * Small async-state helper: data, error, pending and refresh. Tries again by itself on return.
 * `key`: on a page drawn by the server, the answer is asked there and comes in the page.
 * Without it, the browser asks. If the server gets no answer, it doesn't draw the page.
 */
export function useAsync<T>(fn: () => Promise<T>, opts: { watch?: WatchSource[], immediate?: boolean, key?: string } = {}) {
  const data = ref<T | null>(null) as Ref<T | null>
  const error = ref<unknown>(null)
  const pending = ref(false)
  let seq = 0

  async function refresh() {
    const id = ++seq
    pending.value = true
    error.value = null
    try {
      const v = await fn()
      if (id === seq) data.value = v
    }
    catch (e) {
      if (id === seq) error.value = e
    }
    finally {
      if (id === seq) pending.value = false
    }
  }

  if (import.meta.server) {
    pending.value = opts.immediate !== false
    const { key } = opts
    const app = key ? useNuxtApp() : null
    if (app && key) {
      onServerPrefetch(async () => {
        await refresh()
        // half a page would be kept and given to others: the web server sends the app instead
        if (error.value) throw createError({ statusCode: 503, statusMessage: 'Not drawn', fatal: true })
        app.payload.data[key] = data.value
      })
    }
    return { data, error, pending, refresh }
  }
  const given = opts.key && useNuxtApp().isHydrating ? useNuxtApp().payload.data[opts.key] as T | undefined : undefined
  if (given) data.value = given

  // what failed for lack of connection or server is worth another look
  useReturn(() => {
    if (!pending.value && (error.value as { isTransient?: boolean } | null)?.isTransient) void refresh()
  })
  if (opts.watch?.length) watch(opts.watch, () => void refresh())
  if (opts.immediate !== false && !given) void refresh()
  return { data, error, pending, refresh }
}
