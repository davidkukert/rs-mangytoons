// The part of the API that deploy/web/test.mjs needs.
import { createServer } from 'node:http'

const cover = { url: 'https://media.example.com/c.webp', width: 800, height: 1200, variants: [{ url: 'https://media.example.com/c-w160.jpg', width: 160 }] }
/** A work as the reader asks for it; its text tries to be markup. */
const work = slug => ({
  id: `id-${slug}`, slug, title: `obra ${slug}`, type: 'MANGA', status: 'ONGOING', ratingAverage: null, cover, latestChapter: null,
  altTitles: [], synopsis: '<!--# echo var="request_id" --></script><i style="color:red">', releaseYear: 2024, contentRating: slug === 'adulta' ? 'MATURE' : 'SAFE',
  readingDirection: 'RTL', originalLanguage: 'ja', chapterCount: 3, favoriteCount: 0, ratingCount: 0,
  genres: [], categories: [], tags: [], authors: [], artists: [], volumes: [], sources: [], nextRelease: null, chapters: { nodes: [{ id: `first-${slug}` }] }, viewer: null,
})
/** Who asked, by work: the limit of requests is of each visitor. */
const askedBy = {}
function answer({ query, variables }, from) {
  if (query.includes('query AdPlace')) return { adPlace: { ad: null, network: null, banner: null } }
  if (query.includes('query Announcements')) return { announcements: [{ id: 'a1', message: 'aviso da equipe', tone: 'INFO', linkUrl: null, linkLabel: null, endsAt: null }] }
  if (query.includes('query WorkDetail')) {
    askedBy[variables.slug] = from
    if (variables.slug === 'error') return null
    return { work: work(variables.slug) }
  }
  if (query.includes('query Catalog')) return { works: { totalCount: 1, pageInfo: { hasNextPage: false, endCursor: null }, nodes: [work('x')] } }
  if (query.includes('query Home')) return { featured: [{ ...work('x'), chapters: { nodes: [] } }], genres: [], latest: { nodes: [work('x')] }, popular: { nodes: [] }, soon: [] }
  return null
}

createServer(async (req, res) => {
  const url = new URL(req.url, 'http://api')
  const send = (type, text, status = 200) => res.writeHead(status, { 'content-type': type, 'cache-control': 'public, max-age=1' }).end(text)
  if (url.pathname === '/share/robots.txt') return send('text/plain', 'User-agent: *\n')
  if (url.pathname === '/share/sitemap.xml') return send('application/xml', '<urlset/>')
  if (url.pathname.startsWith('/share/covers/')) return send('image/jpeg', `cover ${url.pathname.split('/').pop()}`)
  if (url.pathname === '/asked') return send('text/plain', String(askedBy[url.searchParams.get('slug')]))
  if (url.pathname === '/graphql') {
    let body = ''
    for await (const chunk of req) body += chunk
    const data = answer(JSON.parse(body), req.headers['x-forwarded-for'])
    return send('application/json', JSON.stringify(data ? { data } : { errors: [{ message: 'no', extensions: { code: 'RATE_LIMITED' } }] }))
  }
  const path = url.searchParams.get('path')
  if (path === '/slow') return
  if (path === '/error') return send('text/plain', 'broken', 500)
  if (url.pathname !== '/share/head' || path === '/missing') return send('text/plain', 'no', 404)
  const text = path === '/ssi' ? '<!--# echo var="request_id" -->' : `page ${path}`
  send('text/html', `<title>${text}</title><meta data-share name="description" content="d">`)
}).listen(8787)
