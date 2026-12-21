#!/usr/bin/env node
// Load test for the catalog and reading flows (no dependencies; Node >= 20).
//
//   node scripts/load-test.mjs [--url http://127.0.0.1:8787/graphql]
//        [--duration 30] [--concurrency 32] [--scenario mixed|catalog|reading] [--users 4]
//        [--login <reader> --password <password>]
//
// Each virtual user loops over a scenario that mirrors what the reader app
// sends: home, catalog pages and search, work detail + chapter list, and the
// reader (chapter with signed page URLs) plus progress writes for signed-in
// users. Run against a seeded, non-production database with
// RATE_LIMIT_PER_MINUTE=0 (otherwise the per-IP limit is what gets measured).

const args = Object.fromEntries(
  process.argv.slice(2).reduce((acc, a, i, all) => {
    if (a.startsWith('--')) acc.push([a.slice(2), all[i + 1]])
    return acc
  }, []),
)
const URL = args.url ?? 'http://127.0.0.1:8787/graphql'
const DURATION = Number(args.duration ?? 30) * 1000
const CONCURRENCY = Number(args.concurrency ?? 32)
const SCENARIO = args.scenario ?? 'mixed'

const IMAGE = 'url width height'
const REF = 'id displayNumber title'
const CARD = `id slug title type status cover { ${IMAGE} } latestChapter { ${REF} publishedAt }`
const Q = {
  home: `query Home { latest: works(sort: LATEST_CHAPTER, first: 12) { nodes { ${CARD} } } popular: works(sort: POPULAR, first: 12) { nodes { ${CARD} } } }`,
  catalog: `query Catalog($filter: WorkFilterInput, $sort: WorkSort!) { works(filter: $filter, sort: $sort, first: 24) { totalCount pageInfo { hasNextPage endCursor } nodes { ${CARD} } } }`,
  taxonomies: '{ genres { id slug name } }',
  work: `query WorkDetail($slug: String!) { work(slug: $slug) { ${CARD} altTitles synopsis chapterCount favoriteCount genres { id name } tags { id name } authors { id name } artists { id name } viewer { inLibrary isFavorite } } }`,
  chapters: `query WorkChapters($id: ID!) { work(id: $id) { chapters(first: 50) { totalCount nodes { ${REF} pageCount publishedAt readState { pageNumber } } } } }`,
  chapter: `query ReaderChapter($id: ID!) { chapter(id: $id) { ${REF} pageCount pages { number image { ${IMAGE} } } readState { pageNumber completed } previous { ${REF} } next { ${REF} } work { id slug title readingDirection } } }`,
  progress: `mutation P($i: ReadingProgressInput!) { updateReadingProgress(input: $i) { applied } }`,
}

const stats = new Map() // operation -> { lat: number[], errors: number }
function record(op, ms, ok) {
  let s = stats.get(op)
  if (!s) stats.set(op, (s = { lat: [], errors: 0 }))
  s.lat.push(ms)
  if (!ok) s.errors++
}

async function call(op, variables = {}, token) {
  const started = performance.now()
  let ok = false
  let data
  try {
    const res = await fetch(URL, {
      method: 'POST',
      headers: { 'content-type': 'application/json', ...(token ? { authorization: `Bearer ${token}` } : {}) },
      body: JSON.stringify({ query: Q[op] ?? op, variables }),
    })
    const body = await res.json()
    ok = res.ok && !body.errors
    data = body.data
  }
  catch {
    ok = false
  }
  record(op, performance.now() - started, ok)
  return data
}

const pick = list => list[Math.floor(Math.random() * list.length)]

// Discover the seeded catalog once.
const discovered = await call('catalog', { sort: 'POPULAR' })
if (!discovered) {
  console.error(`API not reachable at ${URL}`)
  process.exit(1)
}
const works = discovered.works.nodes
const chaptersByWork = new Map()
for (const w of works) {
  const d = await call('chapters', { id: w.id })
  chaptersByWork.set(w.id, d.work.chapters.nodes.map(c => c.id))
}
const readable = works.filter(w => chaptersByWork.get(w.id).length)
const searchTerms = ['a', 'neon', 'jade', 'lua', 'dragão', 'xyz']
stats.clear()

// A few signed-in readers (sign-up is rate limited per IP, so keep this small).
const tokens = []
if (SCENARIO !== 'catalog' && args.login) {
  // reuse an existing reader account: --login <user> --password <password>
  const d = await call(
    'mutation($l: String!, $p: String!) { login(input: { login: $l, password: $p }) { accessToken } }',
    { l: args.login, p: args.password ?? '' },
  )
  if (d?.login?.accessToken) tokens.push(d.login.accessToken)
}
else if (SCENARIO !== 'catalog') {
  for (let i = 0; i < Number(args.users ?? 4); i++) {
    const name = `load${Date.now().toString(36)}${i}`
    const d = await call(
      'mutation($e: String!, $u: String!) { register(input: { email: $e, username: $u, password: "senha-de-carga-123" }) { accessToken } }',
      { e: `${name}@example.com`, u: name },
    )
    if (d?.register?.accessToken) tokens.push(d.register.accessToken)
  }
  if (!tokens.length) console.warn('no signed-in users (sign-up rate limit?): reading flow runs anonymously')
}
stats.clear()

async function catalogFlow() {
  await call('home')
  await call('taxonomies')
  await call('catalog', { sort: pick(['UPDATED_DESC', 'POPULAR', 'LATEST_CHAPTER', 'TITLE_ASC']) })
  await call('catalog', { sort: 'POPULAR', filter: { search: pick(searchTerms) } })
  const w = pick(works)
  await call('work', { slug: w.slug })
  await call('chapters', { id: w.id })
}

async function readingFlow(token) {
  const w = pick(readable)
  const chapter = pick(chaptersByWork.get(w.id))
  await call('work', { slug: w.slug }, token)
  const d = await call('chapter', { id: chapter }, token)
  if (token && d?.chapter) {
    for (let page = 1; page <= Math.min(3, d.chapter.pageCount); page++) {
      await call('progress', {
        i: { chapterId: chapter, pageNumber: page, completed: false, clientUpdatedAt: new Date().toISOString(), deviceId: 'load-test' },
      }, token)
    }
  }
}

const deadline = Date.now() + DURATION
let iterations = 0
async function user(i) {
  // half of the virtual users read signed in (sharing the registered accounts)
  const token = i % 2 === 0 && tokens.length ? tokens[i % tokens.length] : undefined
  while (Date.now() < deadline) {
    if (SCENARIO === 'catalog') await catalogFlow()
    else if (SCENARIO === 'reading') await readingFlow(token)
    else if (Math.random() < 0.5) await catalogFlow()
    else await readingFlow(token)
    iterations++
  }
}

const started = performance.now()
await Promise.all(Array.from({ length: CONCURRENCY }, (_, i) => user(i)))
const elapsed = (performance.now() - started) / 1000

const pct = (sorted, p) => sorted[Math.min(sorted.length - 1, Math.floor((p / 100) * sorted.length))]
let total = 0
let errors = 0
const rows = []
for (const [op, s] of [...stats.entries()].sort()) {
  const sorted = [...s.lat].sort((a, b) => a - b)
  total += sorted.length
  errors += s.errors
  rows.push({
    operation: op.length > 20 ? `${op.slice(0, 17)}...` : op,
    requests: sorted.length,
    errors: s.errors,
    'p50 ms': pct(sorted, 50).toFixed(1),
    'p95 ms': pct(sorted, 95).toFixed(1),
    'p99 ms': pct(sorted, 99).toFixed(1),
    'max ms': sorted[sorted.length - 1].toFixed(1),
  })
}
console.log(`scenario=${SCENARIO} concurrency=${CONCURRENCY} duration=${elapsed.toFixed(1)}s iterations=${iterations}`)
console.table(rows)
console.log(`total=${total} errors=${errors} throughput=${(total / elapsed).toFixed(0)} req/s`)
process.exit(errors > total * 0.01 ? 1 : 0)
