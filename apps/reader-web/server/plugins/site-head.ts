/** Tags of each environment, out of reach of the browser's own `<head>` (nuxt.config.ts). */
export default defineNitroPlugin((nitro) => {
  const { siteHead } = useRuntimeConfig()
  nitro.hooks.hook('render:html', (html) => {
    html.head.unshift(siteHead)
  })
})
