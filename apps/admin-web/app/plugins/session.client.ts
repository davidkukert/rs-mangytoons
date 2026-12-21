export default defineNuxtPlugin(async () => {
  useAdminTheme().apply()
  await useSession().init()
})
