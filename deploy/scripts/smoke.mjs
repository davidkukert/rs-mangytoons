#!/usr/bin/env node
// Post-deploy smoke test: health, frontends, catalog, login and reading.
//
//   node deploy/scripts/smoke.mjs --api https://api.example.com \
//     --reader https://leitor.example.com --admin https://admin.example.com
//
// Login and reading are checked when SMOKE_LOGIN / SMOKE_PASSWORD are set
// (use a dedicated reader account, never an administrator). Exit code 1 on
// any failure. Nothing secret is printed.
import { parseArgs } from 'node:util'

const { values: opt } = parseArgs({
  options: {
    api: { type: 'string', default: 'http://127.0.0.1:8787' },
    reader: { type: 'string' },
    admin: { type: 'string' },
    insecure: { type: 'boolean', default: false },
  },
})
if (opt.insecure) process.env.NODE_TLS_REJECT_UNAUTHORIZED = '0'
const api = opt.api.replace(/\/+$/, '')
let failures = 0

async function check(name, fn) {
  const started = performance.now()
  try {
    const detail = await fn()
    console.log(`ok   ${name} (${Math.round(performance.now() - started)} ms)${detail ? ` - ${detail}` : ''}`)
  } catch (e) {
    failures++
    console.log(`FAIL ${name}: ${e.message}`)
  }
}

function assert(cond, message) {
  if (!cond) throw new Error(message)
}

async function gql(query, variables = {}, token) {
  const res = await fetch(`${api}/graphql`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', ...(token ? { authorization: `Bearer ${token}` } : {}) },
    body: JSON.stringify({ query, variables }),
  })
  assert(res.ok, `HTTP ${res.status}`)
  const body = await res.json()
  assert(!body.errors?.length, body.errors?.map((e) => e.extensions?.code ?? e.message).join(', '))
  return body.data
}

await check('api /health', async () => {
  const res = await fetch(`${api}/health`)
  assert(res.status === 200, `HTTP ${res.status}`)
})
await check('api /ready (database + storage)', async () => {
  const res = await fetch(`${api}/ready`)
  assert(res.status === 200, `HTTP ${res.status}`)
})
await check('api security headers', async () => {
  const res = await fetch(`${api}/health`)
  for (const h of ['x-content-type-options', 'content-security-policy']) assert(res.headers.get(h), `missing ${h}`)
  if (api.startsWith('https://')) assert(res.headers.get('strict-transport-security'), 'missing HSTS')
})
await check('api /metrics not public', async () => {
  const res = await fetch(`${api}/metrics`)
  assert(res.status === 401 || res.status === 404, `HTTP ${res.status}`)
})

for (const [name, url] of [['reader', opt.reader], ['admin', opt.admin]]) {
  if (!url) continue
  await check(`${name} frontend`, async () => {
    const res = await fetch(url)
    assert(res.status === 200, `HTTP ${res.status}`)
    const html = await res.text()
    assert(html.includes('<div id="__nuxt"'), 'not the SPA shell')
    assert(!html.includes('__MANGYTOONS_API_URL__'), 'API_URL placeholder was not replaced')
    const csp = res.headers.get('content-security-policy') ?? ''
    // the reader's home has a nonce when ADSENSE_CLIENT is set
    assert(/script-src '(self|nonce-[0-9a-f]{32})'/.test(csp), 'missing CSP')
    const asset = html.match(/src="(\/_nuxt\/[^"]+\.js)"/)?.[1]
    assert(asset, 'no script asset')
    const js = await fetch(new URL(asset, url))
    assert(js.status === 200, `asset HTTP ${js.status}`)
    return `asset cache: ${js.headers.get('cache-control')}`
  })
}

let chapterId
await check('catalog', async () => {
  const data = await gql(`{ works(first: 5) { totalCount nodes { id title chapters(first: 1) { nodes { id } } } } }`)
  chapterId = data.works.nodes.flatMap((w) => w.chapters.nodes.map((c) => c.id))[0]
  return `${data.works.totalCount} published works`
})

const login = process.env.SMOKE_LOGIN
const password = process.env.SMOKE_PASSWORD
if (login && password) {
  let token
  await check('login', async () => {
    const data = await gql(
      `mutation($input: LoginInput!) { login(input: $input) { accessToken user { id } } }`,
      { input: { login, password } },
    )
    token = data.login.accessToken
    assert(token, 'no token')
  })
  if (token) {
    await check('me', async () => {
      const data = await gql(`{ me { id } }`, {}, token)
      assert(data.me?.id, 'no profile')
    })
    if (chapterId) {
      await check('reading (pages + signed image)', async () => {
        const data = await gql(`query($id: ID!) { chapter(id: $id) { pages { number image { url } } } }`, { id: chapterId }, token)
        const pages = data.chapter?.pages ?? []
        assert(pages.length > 0, 'chapter without pages')
        const img = await fetch(pages[0].image.url)
        assert(img.status === 200, `image HTTP ${img.status}`)
        assert((img.headers.get('content-type') ?? '').startsWith('image/'), 'not an image')
        return `${pages.length} pages`
      })
    }
  }
} else {
  console.log('skip login/reading (set SMOKE_LOGIN and SMOKE_PASSWORD)')
}

console.log(failures ? `\n${failures} check(s) failed` : '\nall checks passed')
process.exit(failures ? 1 : 0)
