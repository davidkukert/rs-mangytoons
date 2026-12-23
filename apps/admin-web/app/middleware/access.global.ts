/**
 * Every page except sign-in (and pages marked `public`, such as the design
 * system gallery in development) requires an operator with access to that section.
 */
export default defineNuxtRouteMiddleware((to) => {
  if (to.path === '/entrar' || to.meta.public) return
  const { signedIn, permissions, user } = useSession()
  if (!signedIn.value) return navigateTo({ path: '/entrar', query: to.fullPath !== '/' ? { next: to.fullPath } : {} })
  if (user.value?.needsTwoFactor && to.path !== '/minha-conta') return navigateTo('/minha-conta')
  if (to.path === '/sem-acesso') return
  const needed = requiredFor(to.path)
  if (needed && !needed.some(p => permissions.value.includes(p))) {
    return to.path === '/' ? navigateTo(homeFor(permissions.value)) : navigateTo('/sem-acesso')
  }
})
