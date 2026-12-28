/** Pages drawn by the server: the tags of the API take the place of the title. */
export default defineNitroPlugin((nitro) => {
  nitro.hooks.hook('render:html', (html, { event }) => {
    if (event.path.startsWith('/200.html')) return
    html.head = html.head.map(h => h.replace(/<title>[^<]*<\/title>/, '<!--# include virtual="/__head" -->').replace(/<meta name="description"[^>]*>/, ''))
    setResponseHeader(event, 'cache-control', 'public, max-age=30')
  })
})
