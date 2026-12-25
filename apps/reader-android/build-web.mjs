/**
 * The files of the reader for the app: `www/`, from a build of its own.
 *
 *   API_URL       GraphQL endpoint (default: the API of this computer)
 *   MEDIA_ORIGIN  where the images come from
 *   SITE_URL      the site, for the links people share
 *   ADS_ORIGIN    page of the banners, to test; a release asks the site
 */
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { cpSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const here = fileURLToPath(new URL('.', import.meta.url))
const release = process.argv.includes('--release')
const need = (name, fallback) => {
  const value = process.env[name] || (release ? '' : fallback)
  if (!value) throw new Error(`${name} is required for a release`)
  if (release && !value.startsWith('https://')) throw new Error(`${name} must use https for a release`)
  if (/["'<>\s;]/.test(value)) throw new Error(`${name} has invalid characters`)
  return value.replace(/\/$/, '')
}
const api = need('API_URL', 'http://localhost:8787/graphql')
const media = need('MEDIA_ORIGIN', 'http://127.0.0.1:59000')
const site = need('SITE_URL', 'http://localhost:3000')
// the page of the banners: a release takes the one the site uses
let ads = process.env.ADS_ORIGIN ?? ''
if (release) {
  // a wrong address only shows up in the phone, as images that don't load: the site says which ones it uses
  const page = await fetch(site, { signal: AbortSignal.timeout(20_000) })
  const live = page.headers.get('content-security-policy') ?? ''
  ads = (await page.text()).match(/<meta name="mt-ads" content="([^"]*)"/)?.[1] ?? ''
  const allows = (directive, origin) => live.split(';').some(d => d.trim().startsWith(`${directive} `) && d.trim().split(/\s+/).includes(origin))
  if (!allows('img-src', new URL(media).origin)) throw new Error(`the site ${site} doesn't take images from MEDIA_ORIGIN (${media})`)
  if (!allows('connect-src', new URL(api).origin)) throw new Error(`the site ${site} doesn't use API_URL (${api})`)
}
if (ads && !(release ? /^https:\/\/[a-z0-9.-]+$/ : /^https?:\/\/[a-z0-9.:-]+$/).test(ads)) throw new Error(`the address of the ads is wrong: ${ads}`)
const version = readFileSync(`${here}../../Cargo.toml`, 'utf8').match(/^version = "(.+)"$/m)[1]

execFileSync('npx', ['nuxt', 'generate'], {
  cwd: `${here}../reader-web`,
  stdio: 'inherit',
  // apart from the build of the site and from a development server running
  env: { ...process.env, NUXT_BUILD_DIR: `${here}.nuxt`, NITRO_OUTPUT_DIR: `${here}.output`, NUXT_PUBLIC_API_URL: api, NUXT_PUBLIC_SITE_URL: site, NUXT_PUBLIC_APP_VERSION: version, MT_ADS_ORIGIN: ads },
})
const www = `${here}www`
rmSync(www, { recursive: true, force: true })
// a link Nuxt leaves behind
rmSync(`${here}../reader-web/dist`, { force: true })
cpSync(`${here}.output/public`, www, { recursive: true })
// only for browsers; the app serves index.html for every page
for (const f of ['200.html', '404.html', 'sw.js', 'manifest.webmanifest']) rmSync(`${www}/${f}`, { force: true })

// the same policy the web image sends as a header (deploy/web/entrypoint.sh)
let html = readFileSync(`${www}/index.html`, 'utf8').replace(/<link rel="manifest"[^>]*>/, '').replace(/<link rel="preconnect" href="__MANGYTOONS[^>]*>/, '')
const hashes = [...html.matchAll(/<script(?![^>]*(?:\ssrc=|application\/json))[^>]*>([^<]+)<\/script>/g)]
  .map(m => `'sha256-${createHash('sha256').update(m[1]).digest('base64')}'`)
const policy = `default-src 'self'; script-src 'self' ${[...new Set(hashes)].join(' ')}; style-src 'self'; img-src 'self' data: blob: ${media}; connect-src 'self' ${new URL(api).origin} ${new URL(site).origin}/app/release.json; font-src 'self'; frame-src https://checkout.livepix.gg ${new URL(api).origin}${ads ? ` ${ads}` : ''}; object-src 'none'; base-uri 'self'; form-action 'self'`
html = html.replace('<head>', `<head><meta http-equiv="Content-Security-Policy" content="${policy}">`)
if (!html.includes(policy)) throw new Error('could not write the policy')
writeFileSync(`${www}/index.html`, html)
console.log(`app files: API ${api}, images ${media}, site ${site}, ads ${ads || 'none'}`)
