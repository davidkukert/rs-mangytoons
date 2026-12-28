/**
 * Registers the service worker (public/sw.js): installable app and cached
 * static files, push messages. In development it only does push: Vite serves
 * unhashed modules.
 */
export default defineNuxtPlugin(() => {
  // the app has its files inside, and gets push by itself
  if (!('serviceWorker' in navigator) || isApp()) return
  const register = () => {
    navigator.serviceWorker.register(import.meta.dev ? '/sw.js?dev' : '/sw.js').catch((e: unknown) => {
      console.warn('service worker registration failed', e)
    })
    // a page drawn by the server brings these styles inside it (server/plugins/drawn.ts). The
    // files are for the pages opened without a connection, which get no such help
    void navigator.serviceWorker.ready.then(() => {
      for (const link of document.querySelectorAll<HTMLLinkElement>('link[rel="stylesheet"][disabled]')) {
        fetch(link.href, { priority: 'low' }).catch(() => undefined)
      }
    })
  }
  // after the page has loaded, so it never competes with the first render. And after the app has
  // taken over a page drawn by the server: with a worker arriving in between, the browser
  // downloads the covers again
  onNuxtReady(() => {
    if (document.readyState === 'complete') register()
    else window.addEventListener('load', register, { once: true })
  })
})
