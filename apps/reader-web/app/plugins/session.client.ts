/** Applies the theme and restores the session before the first render. */
export default defineNuxtPlugin(async () => {
  const { theme, apply } = useTheme()
  apply(theme.value)
  await useSession().init()
})
