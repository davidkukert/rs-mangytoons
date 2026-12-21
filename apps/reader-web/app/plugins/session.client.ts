/** Applies the theme and restores the session before the first render. */
export default defineNuxtPlugin(async () => {
  const { apply, watchSystem } = useTheme()
  apply()
  watchSystem()
  await useSession().init()
})
