import { readFile } from 'node:fs/promises'

/**
 * Pages drawn by the server, before the web server puts in what changes from one
 * environment to another (deploy/web/entrypoint.sh).
 */
// how long the web server keeps each page; 0 in the end-to-end tests, which change things and look at once
const KEEP = Number(process.env.PAGES_KEEP_SECONDS || 30)
// the files of the site, in the same image
const FILES = process.env.PAGES_FILES

const sheets = new Map<string, Promise<string | null>>()
/** The styles of a file of the build, which never changes. */
function sheet(path: string) {
  let css = sheets.get(path)
  if (!css) {
    css = readFile(FILES + path, 'utf8').then(
      // from the page, the fonts are in another place
      text => text.replace(/url\((["']?)\.\//g, `url($1${path.slice(0, path.lastIndexOf('/') + 1)}`),
      () => null,
    )
    sheets.set(path, css)
  }
  return css
}

export default defineNitroPlugin((nitro) => {
  nitro.hooks.hook('render:html', async (html, { event }) => {
    if (event.path.startsWith('/200.html')) return
    // the tags of the page come from the API
    html.head = html.head.map(h => h.replace(/<title>[^<]*<\/title>/, '<!--# include virtual="/__head" -->').replace(/<meta name="description"[^>]*>/, ''))
    if (FILES) {
      // the styles come inside the page, which shows up without waiting for more files. The app
      // still looks for the links before it loads a style: `disabled` ones are there, but not downloaded
      const later: string[] = []
      html.head = await Promise.all(html.head.map(async (h) => {
        const links = [...h.matchAll(/<link rel="stylesheet" href="(\/_nuxt\/[\w.-]+\.css)"[^>]*>/g)]
        const found = await Promise.all(links.map(l => sheet(l[1]!)))
        return links.reduce((all, [link], i) => {
          if (found[i] == null) return all
          later.push(link.replace('<link ', '<link disabled '))
          return all.replace(link, () => `<style>${found[i]}</style>`)
        }, h)
      }))
      html.bodyAppend.push(...later)
    }
    // `<`, `>` and `"` are never plain inside a value, so this only finds attributes
    html.body = html.body.map(b => b.replace(/(<[a-z][^<>]*?) style="([^"]*)"/g, (_, tag: string, style: string) => (style ? `${tag} data-style="${style}"` : tag)))
    setResponseHeader(event, 'cache-control', `public, max-age=${KEEP}`)
  })
})
