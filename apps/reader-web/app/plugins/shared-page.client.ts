/**
 * The web server puts tags about the page that was opened (title, canonical
 * address, picture) for search engines and previews. On the next page they
 * would be wrong: the browser's own "Share" uses the canonical address.
 */
export default defineNuxtPlugin(() => {
  const given = document.head.querySelector('meta[name="description"][data-share]')?.getAttribute('content')
  if (!given) return
  // the app has a general description, which would take the place of this one
  const description = useHead({ meta: [{ name: 'description', content: given }] })
  const stop = useRouter().afterEach((to, from) => {
    if (!from.matched.length || to.path === from.path) return
    description?.dispose()
    document.head.querySelectorAll('[data-share]:not([name="description"])').forEach(e => e.remove())
    stop()
  })
})
