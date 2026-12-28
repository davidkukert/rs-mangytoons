/** Applies the theme and restores the session before the first render. */
export default defineNuxtPlugin(async () => {
  const { apply, watchSystem } = useTheme()
  apply()
  watchSystem()
  const { init, signedIn } = useSession()
  const { resume } = usePush()
  const app = useNuxtApp()
  // a page drawn by the server is of nobody: first it comes to life, then the account
  if (app.payload.serverRendered) app.hook('app:mounted', () => void init())
  else await init()
  // signed in now or later: this browser goes on getting push messages
  watch(signedIn, (yes) => {
    if (yes) resume().catch(() => undefined)
  }, { immediate: true })
})
