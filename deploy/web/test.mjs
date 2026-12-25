// Checks the reader's web image as it runs in production: the security
// policy, the tags of each page and what happens without the API.
//   node deploy/web/test.mjs mangytoons-reader:test
import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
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
async function get(url) {
  const res = await fetch(url)
  return { status: res.status, csp: res.headers.get('content-security-policy') ?? '', type: res.headers.get('content-type'), text: await res.text() }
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
  assert.match(page.csp, /frame-src https:\/\/checkout\.livepix\.gg https:\/\/api\.example\.com;/, 'donations')
  // no Android app to offer
  assert.match(page.text, /<meta name="mt-app" content="">/)
  for (const path of ['app/release.json', '.well-known/assetlinks.json']) assert.equal((await get(`${plain}/${path}`)).status, 404)

  // the page of the banners is apart, and only the reader and the app show it
  assert.match(page.text, /<meta name="mt-ads" content="">/)
  run('ads', '--read-only', '--tmpfs', '/tmp', '--tmpfs', '/var/cache/nginx', '-p', '127.0.0.1::8080', '-p', '127.0.0.1::8081',
    ...Object.entries({ API_URL: 'https://api.example.com/graphql', ADS_ORIGIN: 'https://ads.example.com', SITE_ORIGIN: 'https://reader.example.com', ADSTERRA_ORIGIN: 'https://banners.example.net' }).flatMap(([k, v]) => ['-e', `${k}=${v}`]), image)
  const ads = `http://${docker('port', `${id}-ads`, '8081')}`
  for (let i = 0; i < 50 && !await fetch(ads).then(r => r.ok, () => false); i++) await wait(200)
  page = await get(`${ads}/?k=x`)
  assert.match(page.csp, /frame-ancestors https:\/\/reader\.example\.com https:\/\/localhost$/)
  assert.match(page.text, /https:\/\/banners\.example\.net\/' \+ key/)
  assert.doesNotMatch(page.text, /__ADSTERRA/)
  for (const path of ['index.html', 'entrar', '_nuxt/', 'app/release.json']) assert.equal((await get(`${ads}/${path}`)).status, 404, path)
  page = await get(`http://${docker('port', `${id}-ads`, '8080')}/`)
  assert.match(page.csp, /frame-src https:\/\/checkout\.livepix\.gg https:\/\/api\.example\.com https:\/\/ads\.example\.com;/)
  assert.match(page.csp, /script-src 'self' 'sha256-[^;]*;/)
  assert.doesNotMatch(page.csp, /banners|unsafe/)
  assert.match(page.text, /<meta name="mt-ads" content="https:\/\/ads\.example\.com">/)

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

  run('api', '--network-alias', 'api', 'node:22-alpine', 'node', '--input-type=module', '-e', readFileSync(new URL('./fake-api.mjs', import.meta.url), 'utf8'))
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

  // the API goes away: known pages stay as they were, others have the site's tags
  docker('stop', '-t', '0', `${id}-api`)
  started.splice(started.indexOf('api'), 1)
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
