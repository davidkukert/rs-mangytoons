/** Tells the web server, with no secret in it, that this browser has an account:
    it gets the SPA, as there is nothing of the person in the drawn page. */
export default defineNuxtPlugin(() => {
  if (isApp()) return
  watch(useTokens(), (t) => {
    document.cookie = `mt_in=${t ? 1 : ''}; path=/; max-age=${t ? 2_592_000 : 0}; samesite=lax; secure`
  }, { immediate: true })
})
