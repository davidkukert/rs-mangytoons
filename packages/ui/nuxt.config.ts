import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = (path: string) => fileURLToPath(new URL(path, import.meta.url))

// Third-party packages used by the layer are installed in each consuming app
// (the layer has no node_modules of its own). Point them at the app's copy so
// Vite and TypeScript resolve a single instance.
const SHARED_DEPS = ['reka-ui', 'lucide-vue-next']

// Fonts, tokens and base styles always load before the app's own CSS.
const STYLES = ['app/assets/css/fonts.css', 'app/assets/css/tokens.css', 'app/assets/css/base.css'].map(here)

/**
 * Mangytoons design system (Nuxt layer). See packages/ui/README.md.
 *
 * The component gallery (/_ui) exists in development and in builds made with
 * NUXT_UI_GALLERY=1 (CI visual tests) — never in production images.
 */
export default defineNuxtConfig({
  modules: [
    (_options, nuxt) => {
      for (const dep of SHARED_DEPS) {
        nuxt.options.alias[dep] ??= join(nuxt.options.rootDir, 'node_modules', dep)
      }
      // layer files import types from 'vue'; Nuxt only maps vue-router itself
      nuxt.hook('prepare:types', ({ tsConfig }) => {
        const paths = ((tsConfig.compilerOptions ??= {}).paths ??= {})
        paths.vue ??= [join(nuxt.options.rootDir, 'node_modules', 'vue')]
      })
      nuxt.options.css.unshift(...STYLES)
      if (nuxt.options.dev || process.env.NUXT_UI_GALLERY === '1') {
        nuxt.hook('pages:extend', (pages) => {
          pages.push({ name: 'ui-gallery', path: '/_ui', file: here('gallery/UiGallery.vue') })
        })
      }
    },
  ],
  app: {
    // short fade-in between pages (base.css); the old page leaves at once
    pageTransition: { name: 'page', mode: 'out-in' },
  },
})
