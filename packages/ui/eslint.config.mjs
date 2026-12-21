// @ts-check
// Same rules as the apps (Nuxt ESLint config with stylistic), using the
// tooling installed in apps/reader-web: run it through `npm run lint` there.
import { createConfigForNuxt } from '../../apps/reader-web/node_modules/@nuxt/eslint-config/dist/flat.mjs'

export default createConfigForNuxt({
  features: { standalone: true, stylistic: true, typescript: true },
  dirs: { src: ['app', 'gallery', 'tests'] },
}).append({
  rules: {
    'vue/multi-word-component-names': 'off',
  },
})
