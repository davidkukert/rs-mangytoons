/** Runs `fn` when the person comes back to the screen or the connection returns. */
export function useReturn(fn: () => void) {
  if (import.meta.server) return
  const onVisible = () => {
    if (document.visibilityState === 'visible') fn()
  }
  document.addEventListener('visibilitychange', onVisible)
  window.addEventListener('online', onVisible)
  if (getCurrentScope()) {
    onScopeDispose(() => {
      document.removeEventListener('visibilitychange', onVisible)
      window.removeEventListener('online', onVisible)
    })
  }
}
