/**
 * Pages drawn by the server, before the web server puts in what changes from one
 * environment to another (deploy/web/entrypoint.sh).
 */
// how long the web server keeps each page; 0 in the end-to-end tests, which change things and look at once
const KEEP = Number(process.env.PAGES_KEEP_SECONDS || 30)

export default defineNitroPlugin((nitro) => {
  nitro.hooks.hook('render:html', (html, { event }) => {
    if (event.path.startsWith('/200.html')) return
    // the tags of the page come from the API
    html.head = html.head.map(h => h.replace(/<title>[^<]*<\/title>/, '<!--# include virtual="/__head" -->').replace(/<meta name="description"[^>]*>/, ''))
    // `<`, `>` and `"` are never plain inside a value, so this only finds attributes
    html.body = html.body.map(b => b.replace(/(<[a-z][^<>]*?) style="([^"]*)"/g, (_, tag: string, style: string) => (style ? `${tag} data-style="${style}"` : tag)))
    setResponseHeader(event, 'cache-control', `public, max-age=${KEEP}`)
  })
})
