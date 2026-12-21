import type { WatchSource } from 'vue'

/** Small async-state helper: data, error, pending and refresh. */
export function useAsync<T>(fn: () => Promise<T>, opts: { watch?: WatchSource[], immediate?: boolean } = {}) {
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

  if (opts.watch?.length) watch(opts.watch, () => void refresh())
  if (opts.immediate !== false) void refresh()
  return { data, error, pending, refresh }
}
