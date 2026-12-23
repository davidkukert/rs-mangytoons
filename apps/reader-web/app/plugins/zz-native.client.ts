/** In the Android app: opens the page of the notice or link the person touched. */
export default defineNuxtPlugin((nuxtApp) => {
  if (!isApp()) return
  const router = useRouter()
  const go = (path: unknown) => {
    if (isPagePath(path)) void router.push(path)
  }
  window.addEventListener('mtOpen', e => go((e as Event & { path?: string }).path))
  nuxtApp.hook('app:mounted', () => {
    native('openedAt').then(o => go(o.path)).catch(() => undefined)
  })
})
