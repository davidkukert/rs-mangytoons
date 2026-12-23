/** Opening a page by any way counts as seeing the push message about it. */
export default defineNuxtPlugin(() => {
  useRouter().afterEach((to) => {
    void dismissNotices([to.fullPath, to.path])
  })
})
