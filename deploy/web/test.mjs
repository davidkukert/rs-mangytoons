// Checks the reader's web image as it runs in production: the security
// policy, the tags of each page and what happens without the API.
//   node deploy/web/test.mjs mangytoons-reader:test
import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const image = process.argv[2] ?? 'mangytoons-reader:test'
const id = `mt-web-test-${process.pid}`
const docker = (...args) => execFileSync('docker', args, { encoding: 'utf8' }).trim()
const started = []
const wait = ms => new Promise(resolve => setTimeout(resolve, ms))

function run(name, ...args) {
  docker('run', '-d', '--rm', '--name', `${id}-${name}`, '--network', id, ...args)
  started.push(name)
}
async function reader(name, env, from = image) {
  run(name, '--read-only', '--tmpfs', '/tmp', '--tmpfs', '/var/cache/nginx', '-p', '127.0.0.1::8080',
    ...Object.entries({ API_URL: 'https://api.example.com/graphql', MEDIA_ORIGIN: 'https://media.example.com', ...env }).flatMap(([k, v]) => ['-e', `${k}=${v}`]), from)
  const at = `http://${docker('port', `${id}-${name}`, '8080')}`
  for (let i = 0; i < 50; i++) {
    if (await fetch(`${at}/healthz`).then(r => r.ok, () => false)) return at
    await wait(200)
  }
  throw new Error(`${name} did not start: ${docker('logs', `${id}-${name}`)}`)
}
async function get(url, headers = {}) {
  const res = await fetch(url, { headers })
  return { drawn: res.headers.get('x-mt-page') === 'drawn', status: res.status, csp: res.headers.get('content-security-policy') ?? '', type: res.headers.get('content-type'), text: await res.text() }
}
const title = html => html.match(/<title>(.*?)<\/title>/)?.[1]

docker('network', 'create', id)
const app = mkdtempSync(join(tmpdir(), 'mt-app-'))
try {
  const plain = await reader('plain', {})
  let page = await get(`${plain}/obras/x`)
  assert.equal(title(page.text), 'Mangytoons')
  assert.match(page.csp, /script-src 'self' 'sha256-/)
  assert.doesNotMatch(page.text, /__MANGYTOONS|<!--#/)
  assert.doesNotMatch(page.csp, /nonce|cloudflare/)
  assert.match(page.csp, /frame-src https:\/\/checkout\.livepix\.gg https:\/\/acceptable\.a-ads\.com https:\/\/api\.example\.com;/, 'donations and banners')
  // no Android app to offer
  assert.match(page.text, /<meta name="mt-app" content="">/)
  for (const path of ['app/release.json', '.well-known/assetlinks.json']) assert.equal((await get(`${plain}/${path}`)).status, 404)

  const proxied = await reader('proxied', { CLOUDFLARE_SCRIPTS: 'on' })
  page = await get(`${proxied}/obras/x`)
  assert.match(page.csp, /script-src 'self' 'sha256-.* 'nonce-[0-9a-f]{32}' https:\/\/static\.cloudflareinsights\.com;/)
  assert.doesNotMatch(page.csp, /unsafe/)
  assert.notEqual((await get(`${proxied}/obras/x`)).csp, page.csp, 'a new nonce every time')
  assert.match(page.text, /<meta name="referrer" content="same-origin">/)
  assert.doesNotMatch((await get(`${proxied}/redefinir-senha`)).csp, /nonce|cloudflare/, 'secret in the address')
  assert.equal((await fetch(`${proxied}/`)).headers.get('etag'), null)

  const certificate = Array(32).fill('AB').join(':')
  writeFileSync(join(app, 'release.json'), JSON.stringify({ version: '1.2.3', file: 'mangytoons-1.2.3.apk', size: 3, sha256: 'x', certificate }))
  writeFileSync(join(app, 'mangytoons-1.2.3.apk'), 'apk')
  // in production it is a folder of the server; here an image, for Docker may not see this disk
  writeFileSync(join(app, 'Dockerfile'), `FROM ${image}\nCOPY --chmod=755 release.json *.apk /srv/app/\n`)
  docker('build', '-q', '-t', `${id}-app`, app)
  const offering = await reader('offering', {}, `${id}-app`)
  assert.match((await get(`${offering}/aplicativo`)).text, /<meta name="mt-app" content="1.2.3">/)
  assert.equal(JSON.parse((await get(`${offering}/.well-known/assetlinks.json`)).text)[0].target.sha256_cert_fingerprints[0], certificate)
  assert.equal((await get(`${offering}/app/mangytoons-1.2.3.apk`)).type, 'application/vnd.android.package-archive')
  assert.equal((await fetch(`${offering}/app/release.json`)).headers.get('access-control-allow-origin'), '*')

  run('api', '--network-alias', 'api', '-p', '127.0.0.1::8787', 'node:22-alpine', 'node', '--input-type=module', '-e', readFileSync(new URL('./fake-api.mjs', import.meta.url), 'utf8'))
  await wait(1500)
  const full = await reader('full', { API_INTERNAL_URL: 'http://api:8787', ADSENSE_CLIENT: 'ca-pub-1234567890123456' })
  page = await get(`${full}/obras/x?a=1&b=2`)
  assert.equal(title(page.text), 'page /obras/x')
  assert.equal(page.text.match(/<title>/g).length, 1)
  assert.equal(page.text.match(/name="description"/g).length, 1)
  const nonce = page.csp.match(/'nonce-([0-9a-f]{32})'/)[1]
  assert.ok(page.text.includes(`<script nonce="${nonce}"`))
  assert.notEqual((await get(`${full}/obras/x`)).csp, page.csp, 'a new nonce every time')
  // what the API sends is only text here
  assert.equal(title((await get(`${full}/ssi`)).text), '<!--# echo var="request_id" -->')
  assert.match((await get(`${full}/entrar`)).csp, /script-src 'self'/)
  assert.equal(title((await get(`${full}/entrar`)).text), 'page /entrar')
  for (const broken of ['error', 'slow', 'missing']) {
    page = await get(`${full}/${broken}`)
    assert.equal(page.status, 200)
    assert.equal(title(page.text), 'Mangytoons', broken)
    assert.match(page.text, /name="description"/)
  }
  assert.equal(title((await get(`${full}/__head?path=/x`)).text), 'Mangytoons', 'only from inside')
  assert.match((await get(`${full}/robots.txt`)).text, /^User-agent/)
  assert.match((await get(`${full}/sitemap.xml`)).type, /xml/)
  assert.equal((await get(`${full}/ads.txt`)).text.trim(), 'google.com, pub-1234567890123456, DIRECT, f08c47fec0942fa0')
  assert.equal((await get(`${full}/share/covers/0193f000-0000-7000-8000-000000000501`)).text, 'cover 0193f000-0000-7000-8000-000000000501')

  // the public pages, drawn by another container of this same image
  const pages = (...args) => run('pages', '--network-alias', 'pages', '-p', '127.0.0.1::3000', '--read-only', '--tmpfs', '/tmp', '-m', '384m', '-e', 'API_INTERNAL_URL=http://api:8787', '--entrypoint', '/usr/local/bin/mangytoons-pages', ...args, image)
  const stop = (name) => {
    docker('stop', '-t', '0', `${id}-${name}`)
    started.splice(started.indexOf(name), 1)
  }
  const withPages = { API_INTERNAL_URL: 'http://api:8787', PAGES_URL: 'http://pages:3000' }
  const site = await reader('site', withPages)
  page = await get(`${site}/obras/x`)
  assert.ok(!page.drawn && page.status === 200 && page.text.includes('spa-shell'), 'without the other server, the app')
  pages()
  for (let i = 0; i < 50 && !(await get(`${site}/obras/w${i}`)).drawn; i++) await wait(200)
  page = await get(`${site}/obras/x?utm_source=y`, { 'x-forwarded-for': '203.0.113.9' })
  assert.ok(page.drawn)
  assert.match(page.text, /<h1[^>]*>\s*obra x\s*</)
  assert.equal(title(page.text), 'page /obras/x')
  assert.equal(page.text.match(/<title>/g).length, 1)
  assert.doesNotMatch(page.text, /__MANGYTOONS|<!--#/)
  assert.match(page.text, /<link rel="preconnect" href="https:\/\/media\.example\.com">/)
  // text of a work is only text
  assert.ok(!page.text.includes('<i style'))
  assert.match(page.text, /&lt;!--# echo/)
  // nothing of the first screen comes later and pushes the rest
  assert.match(page.text, /data-notice="a1"[\s\S]*aviso da equipe/)
  assert.match(page.text, /href="\/ler\/first-x"/)
  // the styles come inside, with the nonce of this visit, and no file holds the page
  const styled = ({ text, csp }) => {
    const nonce = csp.match(/style-src 'self' 'nonce-([0-9a-f]{32})';/)[1]
    const tags = text.match(/<style[^>]*>/g)
    assert.ok(tags.length > 3 && tags.every(tag => tag === `<style nonce="${nonce}">`), String(tags))
    assert.doesNotMatch(text.split('</head>')[0], /rel="stylesheet"|url\(["']?\.\//)
    // there for the app to find, not to download again
    assert.match(text.split('</head>')[1], /<link disabled rel="stylesheet" href="\/_nuxt\//)
    assert.doesNotMatch(text, /<link rel="stylesheet"/)
    return nonce
  }
  assert.notEqual(styled(page), styled(await get(`${site}/obras/x`)), 'kept, but with a new nonce')
  // compressed also behind the proxy, which doesn't do it by itself (fetch() can't say what came)
  const sent = execFileSync('curl', ['-s', '-o', '/dev/null', '-D', '-', '-H', 'Accept-Encoding: gzip', '-H', 'Via: 2.0 Caddy', `${site}/obras/x`], { encoding: 'utf8' })
  assert.match(sent, /content-encoding: gzip/i)
  // the policy refuses the attribute, and takes every script by its hash
  assert.doesNotMatch(page.text.replace(/<script[\s\S]*?<\/script>/g, ''), /<[a-z][^<>]* style="/)
  assert.match(page.text, / data-style="/)
  const allowed = (html, csp) => {
    for (const [, attributes, body] of html.matchAll(/<script([^>]*)>([^<]*)<\/script>/g)) {
      if (/ src=|application\/(ld\+)?json/.test(attributes)) continue
      const hash = createHash('sha256').update(body).digest('base64')
      assert.ok(csp.includes(`'sha256-${hash}'`), `not in the policy: ${body.slice(0, 80)}`)
    }
  }
  allowed(page.text, page.csp)
  assert.equal((await fetch(`http://${docker('port', `${id}-api`, '8787')}/asked?slug=x`).then(r => r.text())), '203.0.113.9', 'the API knows who asked')
  for (const path of ['', 'catalogo']) assert.ok((await get(`${site}/${path}`)).drawn, path)
  // these are the app: an account, filters, works for adults, no answer from the API, other pages
  assert.ok(!(await get(`${site}/obras/x`, { cookie: 'mt_in=1' })).drawn)
  for (const path of ['catalogo?genero=1', 'obras/adulta', 'obras/error', 'entrar', 'ler/1']) {
    page = await get(`${site}/${path}`)
    assert.ok(!page.drawn && page.status === 200 && page.text.includes('spa-shell'), path)
    assert.doesNotMatch(page.text, /obra adulta|c-w160/)
  }

  const ads = await reader('ads', { ...withPages, ADSENSE_CLIENT: 'ca-pub-1234567890123456', CLOUDFLARE_SCRIPTS: 'on' })
  page = await get(`${ads}/obras/x`)
  assert.ok(page.drawn)
  const drawnNonce = page.csp.match(/'nonce-([0-9a-f]{32})'/)[1]
  // the data of the API's tags aside, every script has the nonce
  for (const [tag] of page.text.matchAll(/<script(?! data-share)[^>]*>/g)) assert.ok(tag.includes(`nonce="${drawnNonce}"`), tag)
  assert.match(page.text, /<meta name="referrer" content="same-origin">/)
  assert.notEqual((await get(`${ads}/obras/x`)).csp, page.csp, 'kept, but with a new nonce')
  const cloud = await reader('cloud', { ...withPages, CLOUDFLARE_SCRIPTS: 'on', MEDIA_ORIGIN: '' })
  page = await get(`${cloud}/obras/x`)
  assert.ok(page.drawn)
  assert.doesNotMatch(page.text, /__MANGYTOONS/)
  allowed(page.text, page.csp)

  // of another build, its files would not be here
  const other = await fetch(`http://${docker('port', `${id}-pages`, '3000')}/obras/x`, { headers: { 'x-mt-build': 'other' } })
  assert.equal(other.status, 503)
  stop('pages')
  page = await get(`${site}/obras/new`)
  assert.ok(!page.drawn && page.status === 200 && page.text.includes('spa-shell'), 'it went away')

  // the API goes away: known pages stay as they were, others have the site's tags
  stop('api')
  const before = Date.now()
  page = await get(`${full}/obras/other`)
  assert.equal(title(page.text), 'Mangytoons')
  assert.ok(Date.now() - before < 4000, 'does not wait long')
  assert.equal(title((await get(`${full}/obras/x`)).text), 'page /obras/x')
  console.log('web image ok')
}
finally {
  rmSync(app, { recursive: true })
  // one that didn't start is already gone, and must not hide why
  for (const name of started) spawnSync('docker', ['stop', '-t', '0', `${id}-${name}`])
  spawnSync('docker', ['rmi', '-f', `${id}-app`])
  spawnSync('docker', ['network', 'rm', id])
}
