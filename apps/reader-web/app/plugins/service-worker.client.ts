/**
 * Registers the service worker (public/sw.js): installable app and cached
 * static files. Not in development, where Vite serves unhashed modules.
 */
export default defineNuxtPlugin(() => {
  if (import.meta.dev || !('serviceWorker' in navigator)) return
  const register = () => {
    navigator.serviceWorker.register('/sw.js').catch((e: unknown) => {
      console.warn('service worker registration failed', e)
    })
  }
  // after the page has loaded, so it never competes with the first render
  if (document.readyState === 'complete') register()
  else window.addEventListener('load', register, { once: true })
})
