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
  }
  // after the page has loaded, so it never competes with the first render
  if (document.readyState === 'complete') register()
  else window.addEventListener('load', register, { once: true })
})
