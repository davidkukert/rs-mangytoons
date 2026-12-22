/** Applies the theme and restores the session before the first render. */
export default defineNuxtPlugin(async () => {
  const { apply, watchSystem } = useTheme()
  apply()
  watchSystem()
  const { init, signedIn } = useSession()
  const { resume } = usePush()
  await init()
  // signed in now or later: this browser goes on getting push messages
  watch(signedIn, (yes) => {
    if (yes) resume().catch(() => undefined)
  }, { immediate: true })
})
