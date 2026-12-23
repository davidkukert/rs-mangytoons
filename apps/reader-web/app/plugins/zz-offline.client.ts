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
    downloads.load().then(downloads.sync).catch(() => undefined).then(downloads.resume)
  }
  watch(signedIn, yes => yes && online(), { immediate: true })
  window.addEventListener('online', () => {
    if (tokens.value) refreshUser().then(online).catch(() => undefined)
  })
  // the server may have been away with the internet on: no event tells when it returns
  useReturn(() => {
    if (!tokens.value) return
    if (!signedIn.value) return void refreshUser().catch(() => undefined)
    if (saver.hasPending) void saver.flush()
    if (downloads.waiting.value.length) downloads.wake()
  })
  // another tab goes through the line, or added to it
  window.addEventListener('storage', (e) => {
    if (e.key === 'mt.download-queue') downloads.load().then(downloads.resume).catch(() => undefined)
  })
  // signed out here, or the session ended
  watch(tokens, (t) => {
    if (t) return
    saver.reset()
    downloads.wipe().catch(() => undefined)
  }, { immediate: true, flush: 'sync' })
})
