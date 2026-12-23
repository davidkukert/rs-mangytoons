// The part of the API that deploy/web/test.mjs needs.
import { createServer } from 'node:http'

createServer((req, res) => {
  const url = new URL(req.url, 'http://api')
  const send = (type, text, status = 200) => res.writeHead(status, { 'content-type': type, 'cache-control': 'public, max-age=1' }).end(text)
  if (url.pathname === '/share/robots.txt') return send('text/plain', 'User-agent: *\n')
  if (url.pathname === '/share/sitemap.xml') return send('application/xml', '<urlset/>')
  if (url.pathname.startsWith('/share/covers/')) return send('image/jpeg', `cover ${url.pathname.split('/').pop()}`)
  const path = url.searchParams.get('path')
  if (path === '/slow') return
  if (path === '/error') return send('text/plain', 'broken', 500)
  if (url.pathname !== '/share/head' || path === '/missing') return send('text/plain', 'no', 404)
  const text = path === '/ssi' ? '<!--# echo var="request_id" -->' : `page ${path}`
  send('text/html', `<title>${text}</title><meta data-share name="description" content="d">`)
}).listen(8787)
