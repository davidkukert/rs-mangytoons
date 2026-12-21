// https://nuxt.com/docs/api/configuration/nuxt-config
import { fileURLToPath } from 'node:url'

const webCore = fileURLToPath(new URL('../../packages/web-core/src', import.meta.url))

export default defineNuxtConfig({
  extends: ['../../packages/ui'],
  modules: ['@nuxt/eslint'],
  // Static SPA: the app only talks to the GraphQL API (see ADR 0005).
  ssr: false,
  devtools: { enabled: false },
  app: {
    head: {
      title: 'Mangytoons',
      htmlAttrs: { lang: 'pt-BR' },
      meta: [
        { name: 'viewport', content: 'width=device-width, initial-scale=1, viewport-fit=cover' },
        { name: 'description', content: 'Leia mangás, manhwas e manhuas.' },
        { name: 'theme-color', content: '#fbfbfd' },
        // signed media URLs and reset tokens must not leak through Referer
        { name: 'referrer', content: 'no-referrer' },
      ],
    },
  },
  css: ['~/assets/main.css'],
  runtimeConfig: {
    public: {
      // Overridden by NUXT_PUBLIC_API_URL
      apiUrl: 'http://localhost:8787/graphql',
    },
  },
  // shared GraphQL client, session handling and formatting (packages/web-core)
  alias: { '#web-core': webCore },
  devServer: { port: 3000 },
  compatibilityDate: '2026-12-01',
  vite: { server: { fs: { allow: [webCore] } } },
  typescript: { strict: true },
  eslint: {
    config: { stylistic: true },
  },
})
