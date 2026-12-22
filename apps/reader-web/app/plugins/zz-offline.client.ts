/** Offline reading: reads what is kept, checks it online and sends the progress. */
export default defineNuxtPlugin(() => {
  const { signedIn, refreshUser } = useSession()
  const tokens = useTokens()
  const downloads = useDownloads()
  const { saver } = useProgressSaver()

  /** Not fatal: tried again when the connection returns. */
  const online = () => {
    saver.restore()
    void saver.flush()
    downloads.load().then(downloads.sync).catch(() => undefined)
  }
  watch(signedIn, yes => yes && online(), { immediate: true })
  window.addEventListener('online', () => {
    if (tokens.value) refreshUser().then(online).catch(() => undefined)
  })
  // signed out here, or the session ended
  watch(tokens, (t) => {
    if (t) return
    saver.reset()
    downloads.wipe().catch(() => undefined)
  }, { immediate: true, flush: 'sync' })
})
