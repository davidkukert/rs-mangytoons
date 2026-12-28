// https://nuxt.com/docs/api/configuration/nuxt-config
import { fileURLToPath } from 'node:url'

const webCore = fileURLToPath(new URL('../../packages/web-core/src', import.meta.url))

const API_URL = process.env.NUXT_PUBLIC_API_URL ?? 'http://localhost:8787/graphql'
const IN_IMAGE = !API_URL.startsWith('http')
// Tags with what the web image only knows at start-up (deploy/web/entrypoint.sh). They
// go straight to the HTML (server/plugins/site-head.ts): in `app.head` the browser would
// write them again as they were built, over what the web server put in.
const SITE_HEAD = [
  // signed media URLs and reset tokens must not leak through Referer
  '<meta name="referrer" content="no-referrer">',
  // version of the Android app to download here
  `<meta name="mt-app" content="${IN_IMAGE ? '__MANGYTOONS_APP_VERSION__' : process.env.MT_APP_VERSION ?? ''}">`,
  // the first GraphQL request leaves right after the app starts; a preconnect only
  // uses the origin, so the placeholder can stand for the whole address
  `<link rel="preconnect" href="${IN_IMAGE ? API_URL : new URL(API_URL).origin}" crossorigin="anonymous">`,
  // covers come from the storage: filled in from MEDIA_ORIGIN, or dropped
  ...(IN_IMAGE ? ['<link rel="preconnect" href="__MANGYTOONS_MEDIA_ORIGIN__">'] : []),
].join('')
const THEME_BOOT = `(function(){var t='dark';try{t=localStorage.getItem('mt.theme')||t}catch(e){}if(['light','dark','sepia'].indexOf(t)!==-1)document.documentElement.dataset.theme=t;else if(t!=='system')document.documentElement.dataset.theme='dark'})()`

// With NUXT_SSR=1 (the web image) there is also a server that draws the public pages,
// as seen by who isn't signed in; everything else stays a SPA. See ADR 0009.
// In a drawn page the styles of single elements come as `data-style` (server/plugins):
// the policy refuses the attribute. Same rules as THEME_BOOT.
const STYLES_BOOT = `document.querySelectorAll('[data-style]').forEach(function(e){e.style.cssText=e.dataset.style;e.removeAttribute('data-style')})`
// And the notice of the team already closed here (AnnouncementBar) is hidden as soon as it
// arrives: a slow device paints the top of the page before the end of it is read.
const NOTICE_BOOT = `(function(){try{var c=JSON.parse(localStorage.getItem('mangytoons.avisos-fechados'))||[];if(c.length){var o=new MutationObserver(function(){var n=document.querySelector('[data-notice]');if(n){n.hidden=c.indexOf(n.dataset.notice)!==-1;o.disconnect()}});o.observe(document,{childList:true,subtree:true});document.addEventListener('DOMContentLoaded',function(){o.disconnect()})}}catch(e){}})()`
const SSR = process.env.NUXT_SSR === '1'

export default defineNuxtConfig({
  extends: ['../../packages/ui'],
  modules: ['@nuxt/eslint'],
  // Static SPA: the app only talks to the GraphQL API (see ADR 0005).
  ssr: SSR,
  // the policy (CSP) has no 'unsafe-inline': styles stay in files
  ...(SSR
    ? {
        features: { inlineStyles: false },
        routeRules: {
          '/**': { ssr: false },
          '/': { ssr: true },
          '/catalogo': { ssr: true },
          '/obras/**': { ssr: true },
        },
      }
    : {}),
  devtools: { enabled: false },
  app: {
    head: {
      title: 'Mangytoons',
      htmlAttrs: { lang: 'pt-BR' },
      meta: [
        { name: 'viewport', content: 'width=device-width, initial-scale=1, viewport-fit=cover' },
        { name: 'description', content: 'Leia mangás, manhwas e manhuas.' },
        // updated at runtime to the active theme's background (useTheme)
        { name: 'theme-color', content: '#111113' },
      ],
      link: [
        { rel: 'icon', href: '/favicon.ico', sizes: '32x32' },
        { rel: 'icon', href: '/favicon.svg', type: 'image/svg+xml' },
        { rel: 'apple-touch-icon', href: '/apple-touch-icon.png' },
        { rel: 'manifest', href: '/manifest.webmanifest' },
      ],
      script: [
        // apply the saved theme before the first paint (no flash of the OS
        // theme); same rules as useTheme. Single line, without "<": the web
        // image hashes inline scripts for its CSP (deploy/web/entrypoint.sh).
        { innerHTML: THEME_BOOT },
        ...(SSR ? [{ innerHTML: NOTICE_BOOT }, { innerHTML: STYLES_BOOT, tagPosition: 'bodyClose' as const }] : []),
      ],
    },
  },
  css: ['~/assets/main.css'],
  runtimeConfig: {
    // NUXT_API_INTERNAL_URL: the API from inside the server's network (SSR only)
    apiInternalUrl: '',
    siteHead: SITE_HEAD,
    public: {
      // Overridden by NUXT_PUBLIC_API_URL
      apiUrl: 'http://localhost:8787/graphql',
      // NUXT_PUBLIC_SITE_URL: only in the Android app, for the links people share
      siteUrl: '',
      // NUXT_PUBLIC_APP_VERSION: only in the Android app, its own version
      appVersion: '',
    },
  },
  // the Android app has a build of its own (apps/reader-android/build-web.mjs)
  buildDir: process.env.NUXT_BUILD_DIR,
  // shared GraphQL client, session handling and formatting (packages/web-core)
  alias: { '#web-core': webCore },
  devServer: { port: 3000 },
  compatibilityDate: '2026-12-01',
  nitro: {
    ...(process.env.NITRO_OUTPUT_DIR ? { output: { dir: process.env.NITRO_OUTPUT_DIR } } : {}),
    // the SPA of every other page, and of these when the server of pages fails
    ...(SSR ? { prerender: { routes: ['/200.html'], crawlLinks: false } } : {}),
  },
  vite: { server: { fs: { allow: [webCore] } } },
  typescript: { strict: true },
  eslint: {
    config: { stylistic: true },
  },
})
