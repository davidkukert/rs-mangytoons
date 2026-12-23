import { isNetworkPage } from '~/utils/ads'

/**
 * Once the code of the ad network runs, it stays until the page is reloaded.
 * So the pages where it may not be are opened anew, without it.
 */
export default defineNuxtPlugin(() => {
  const { loaded } = useAdNetwork()
  useRouter().beforeEach((to) => {
    if (!loaded() || isNetworkPage(to.path)) return
    location.assign(to.fullPath)
    return false
  })
})
