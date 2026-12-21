/** Pages under this middleware require a signed-in user. */
export default defineNuxtRouteMiddleware((to) => {
  const { signedIn } = useSession()
  if (!signedIn.value) return navigateTo({ path: '/entrar', query: { next: to.fullPath } })
})
