// Prototype, not for production: stands where the API would be, to measure pages
// that come with their first answers, their cover and their first screen.
//   API=http://127.0.0.1:8787 PORT=8790 node deploy/web/prototype-first.ts
import { createServer } from 'node:http'
import { answerKey } from '../../apps/reader-web/app/utils/first-answers.ts'
import { AD, CATALOG, HOME, WORK_DETAIL } from '../../apps/reader-web/app/graphql/operations.ts'

const API = process.env.API ?? 'http://127.0.0.1:8787'
interface Cover { url: string, width: number, height: number, variants: { url: string, width: number }[] }
interface Work { title: string, synopsis: string, cover: Cover | null, contentRating?: string }

const escape = (t: string) => t.replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`)
async function ask(query: string, variables: Record<string, unknown>) {
  const r = await fetch(`${API}/graphql`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ query, variables }) })
  const { data, errors } = await r.json() as { data: Record<string, never>, errors?: unknown }
  if (errors) throw new Error(JSON.stringify(errors))
  return { key: answerKey(query, variables), data: data as never }
}
const srcset = (c: Cover) => escape([...c.variants, c].map(v => `${v.url} ${v.width}w`).join(', '))

async function page(path: string) {
  const slug = /^\/obras\/([^/]+)\/?$/.exec(path)?.[1]
  let answers, work: Work | null = null, sizes = '(max-width: 47.99rem) 7rem, 13rem'
  if (path === '/') {
    answers = await Promise.all([ask(HOME, { signedIn: false }), ask(AD, { p: 'HOME', a: false })])
    work = (answers[0].data as { featured: Work[] }).featured[0] ?? null
  }
  else if (slug) {
    answers = await Promise.all([ask(WORK_DETAIL, { slug }), ask(AD, { p: 'WORK', w: slug, a: false })])
    work = (answers[0].data as { work: Work | null }).work
    sizes = '(max-width: 47.99rem) 7.5rem, 15rem'
  }
  else if (path === '/catalogo') {
    // only without filters: the path doesn't tell them
    answers = await Promise.all([ask(CATALOG, { filter: {}, sort: 'UPDATED_DESC' }), ask(AD, { p: 'CATALOG', a: false })])
    work = (answers[0].data as { works: { nodes: Work[] } }).works.nodes[0] ?? null
    sizes = '12rem'
  }
  // works for adults show nothing outside the app
  if (work?.contentRating === 'MATURE') work = null
  return { answers: answers ?? [], work, sizes, kind: slug ? 'work' : path === '/' ? 'home' : '' }
}

createServer(async (req, res) => {
  const url = new URL(req.url!, 'http://x')
  const path = url.searchParams.get('path') ?? '/'
  const send = (body: string) => res.writeHead(200, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'public, max-age=30' }).end(body)
  try {
    if (url.pathname === '/share/head') {
      const [head, p] = await Promise.all([fetch(`${API}${req.url}`).then(r => r.text()), page(path)])
      const json = JSON.stringify(Object.fromEntries(p.answers.map(a => [a.key, a.data]))).replaceAll('<', '\\u003c')
      const cover = p.work?.cover
      return send(`${head}${cover ? `<link rel="preload" as="image" fetchpriority="high" imagesrcset="${srcset(cover)}" imagesizes="${p.sizes}">` : ''}${p.answers.length ? `<script type="application/json" id="mt-first">${json}</script>` : ''}`)
    }
    if (url.pathname === '/share/first') {
      const { work, sizes, kind } = await page(path)
      if (!work?.cover || !kind) return send('')
      return send(`<div class="first ${kind}"><img class="first-behind" src="${escape([...work.cover.variants].sort((a, b) => a.width - b.width)[0]?.url ?? work.cover.url)}" alt=""><img src="${escape(work.cover.url)}" srcset="${srcset(work.cover)}" sizes="${sizes}" alt="" fetchpriority="high"><div><strong>${escape(work.title)}</strong><p>${escape(work.synopsis.slice(0, 160))}</p></div></div>`)
    }
    const r = await fetch(`${API}${req.url}`)
    res.writeHead(r.status, { 'content-type': r.headers.get('content-type') ?? '' }).end(Buffer.from(await r.arrayBuffer()))
  }
  catch (e) {
    console.error(e)
    res.writeHead(500).end()
  }
}).listen(Number(process.env.PORT ?? 8790), '0.0.0.0')
