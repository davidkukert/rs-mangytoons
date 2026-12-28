/*
 * Mangytoons reader service worker (light PWA, see docs/frontend/reader.md).
 *
 * Only same-origin static files are cached:
 *   - /_nuxt/*  hashed build assets: cache first (they never change), the
 *               cache keeps the most recent MAX_ASSETS entries;
 *   - icons, fonts, manifest: served from cache, refreshed in the background;
 *   - pages:    network first; offline, the last app shell that loaded.
 * The GraphQL API and the signed media URLs live on other origins and are
 * never intercepted, so no user data or signed URL is ever stored here.
 * Push messages come encrypted for this browser and only say what happened.
 */
const VERSION = 'v1'
const ASSETS = `mt-assets-${VERSION}`
const STATIC = `mt-static-${VERSION}`
const SHELL = `mt-shell-${VERSION}`
const SHELL_KEY = '/__shell'
// more than one whole build: the screens to read offline must not be dropped
const MAX_ASSETS = 250
// registered as /sw.js?dev by the development server: nothing is cached
const DEV = new URL(self.location.href).searchParams.has('dev')
const STATIC_FILES = /\.(?:png|svg|ico|woff2|webmanifest)$/

self.addEventListener('install', () => self.skipWaiting())

self.addEventListener('activate', (event) => {
  const current = [ASSETS, STATIC, SHELL]
  event.waitUntil(
    caches.keys()
      .then(keys => Promise.all(keys.filter(k => k.startsWith('mt-') && !current.includes(k)).map(k => caches.delete(k))))
      .then(() => self.clients.claim()),
  )
})

async function trim(cacheName, max) {
  const cache = await caches.open(cacheName)
  const keys = await cache.keys()
  await Promise.all(keys.slice(0, Math.max(0, keys.length - max)).map(k => cache.delete(k)))
}

async function cacheFirst(request) {
  const cached = await caches.match(request)
  if (cached) return cached
  const response = await fetch(request)
  if (response.ok) {
    const cache = await caches.open(ASSETS)
    await cache.put(request, response.clone())
    await trim(ASSETS, MAX_ASSETS)
  }
  return response
}

async function staleWhileRevalidate(request, event) {
  const cache = await caches.open(STATIC)
  const cached = await cache.match(request)
  const refresh = fetch(request).then((response) => {
    if (response.ok) return cache.put(request, response.clone()).then(() => response)
    return response
  })
  if (cached) {
    event.waitUntil(refresh.catch(() => undefined))
    return cached
  }
  return refresh
}

async function networkFirstPage(request, event) {
  try {
    const response = await fetch(request)
    if (response.ok) {
      // not the page itself: it may have been drawn by the server, for one address
      event.waitUntil(fetch('/200.html').then(async (shell) => {
        // a server may redirect to /200, and browsers refuse a redirected answer for a page: a copy isn't one
        if (shell.ok) await (await caches.open(SHELL)).put(SHELL_KEY, new Response(shell.body, { headers: shell.headers }))
      }).catch(() => undefined))
    }
    return response
  }
  catch (error) {
    // every route is the same SPA shell, so the last one works offline
    const shell = await caches.match(SHELL_KEY)
    if (shell) return shell
    throw error
  }
}

self.addEventListener('fetch', (event) => {
  const { request } = event
  if (DEV || request.method !== 'GET') return
  const url = new URL(request.url)
  if (url.origin !== self.location.origin) return // API and signed media: untouched
  if (url.pathname.startsWith('/app/')) return // the Android app to download
  if (request.mode === 'navigate') {
    event.respondWith(networkFirstPage(request, event))
  }
  else if (url.pathname.startsWith('/_nuxt/')) {
    event.respondWith(cacheFirst(request))
  }
  else if (STATIC_FILES.test(url.pathname) && url.pathname !== '/sw.js') {
    event.respondWith(staleWhileRevalidate(request, event))
  }
})

self.addEventListener('push', (event) => {
  let notice = {}
  try {
    notice = event.data?.json() ?? {}
  }
  catch { /* not ours */ }
  // the browser requires something visible for each message
  event.waitUntil(self.registration.showNotification(notice.title || 'Mangytoons', {
    body: notice.body,
    icon: '/icon-192.png',
    tag: notice.url,
    data: { url: notice.url },
  }))
})

self.addEventListener('notificationclick', (event) => {
  event.notification.close()
  // only pages of this site
  const url = new URL(event.notification.data?.url || '/notificacoes', self.location.origin)
  const target = url.origin === self.location.origin ? url.href : self.location.origin
  event.waitUntil(
    self.clients.matchAll({ type: 'window', includeUncontrolled: true })
      .then(windows => windows.find(w => w.url === target)?.focus() ?? self.clients.openWindow(target)),
  )
})
