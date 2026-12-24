import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { createHmac } from 'node:crypto'
import { deflateRawSync, deflateSync } from 'node:zlib'
import { expect, type Page } from '@playwright/test'
import AxeBuilder from '@axe-core/playwright'
import { ADMIN_LOGIN, API_URL } from './env'

/** Calls the GraphQL API directly (setup and cleanup only). */
export async function gql<T = Record<string, unknown>>(query: string, variables: Record<string, unknown> = {}, token?: string, headers: Record<string, string> = {}): Promise<T> {
  const res = await fetch(API_URL, {
    method: 'POST',
    headers: { 'content-type': 'application/json', ...(token ? { authorization: `Bearer ${token}` } : {}), ...headers },
    body: JSON.stringify({ query, variables }),
  })
  const body = await res.json() as { data?: T, errors?: { message: string }[] }
  if (body.errors?.length) throw new Error(body.errors.map(e => e.message).join('; '))
  return body.data as T
}

/**
 * Another address for each account set up through the API: the sign-in and
 * sign-up limits are per IP, and here every test comes from the same one. The
 * API only believes it when started with TRUST_PROXY=true, as in the CI.
 */
function otherAddress(): Record<string, string> {
  const n = () => Math.floor(Math.random() * 254) + 1
  return { 'x-forwarded-for': `10.${n()}.${n()}.${n()}` }
}

/** The same for a page that signs in many times. */
export async function useOwnAddress(page: Page) {
  const own = otherAddress()
  await page.route(API_URL.replace(/^.*(?=\/graphql)/, '**'), r => r.continue({ headers: { ...r.request().headers(), ...own } }))
}

export function uniqueName(prefix: string): string {
  return `${prefix}${Date.now().toString(36)}${Math.floor(Math.random() * 1000)}`
}

/** Registers a reader account through the API and returns its credentials. */
export async function registerReader(): Promise<{ login: string, password: string }> {
  const login = uniqueName('e2e')
  const password = 'senha-segura-123'
  await gql(`mutation($e: String!, $u: String!, $p: String!) {
    register(input: { email: $e, username: $u, password: $p, displayName: "Leitora E2E" }) { user { id } }
  }`, { e: `${login}@example.com`, u: login, p: password }, undefined, otherAddress())
  return { login, password }
}

const crcTable = Array.from({ length: 256 }, (_, n) => {
  let c = n
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1
  return c >>> 0
})
function crc(buf: Buffer): number {
  let c = 0xffffffff
  for (const b of buf) c = crcTable[(c ^ b) & 0xff]! ^ (c >>> 8)
  return (c ^ 0xffffffff) >>> 0
}
function chunk(type: string, data: Buffer): Buffer {
  const len = Buffer.alloc(4)
  len.writeUInt32BE(data.length)
  const td = Buffer.concat([Buffer.from(type), data])
  const c = Buffer.alloc(4)
  c.writeUInt32BE(crc(td))
  return Buffer.concat([len, td, c])
}

/** A valid RGB PNG with a vertical gradient (fictional test artwork). */
export function png(width: number, height: number, rgb: [number, number, number]): Buffer {
  const ihdr = Buffer.alloc(13)
  ihdr.writeUInt32BE(width, 0)
  ihdr.writeUInt32BE(height, 4)
  ihdr[8] = 8
  ihdr[9] = 2
  const raw = Buffer.alloc((width * 3 + 1) * height)
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const o = y * (width * 3 + 1) + 1 + x * 3
      raw[o] = rgb[0]
      raw[o + 1] = (rgb[1] + y) & 255
      raw[o + 2] = rgb[2]
    }
  }
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk('IHDR', ihdr),
    chunk('IDAT', deflateSync(raw)),
    chunk('IEND', Buffer.alloc(0)),
  ])
}

/** A ZIP archive (deflate) with the given files. */
export function zip(files: { path: string, data: Buffer }[]): Buffer {
  const local: Buffer[] = []
  const central: Buffer[] = []
  let offset = 0
  for (const f of files) {
    const name = Buffer.from(f.path, 'utf8')
    const body = deflateRawSync(f.data)
    // fields shared by the local and the central headers: UTF-8 names, deflate, 2026-01-01
    const common = Buffer.alloc(26)
    common.writeUInt16LE(20, 0)
    common.writeUInt16LE(0x0800, 2)
    common.writeUInt16LE(8, 4)
    common.writeUInt16LE(0x5c21, 8)
    common.writeUInt32LE(crc(f.data), 10)
    common.writeUInt32LE(body.length, 14)
    common.writeUInt32LE(f.data.length, 18)
    common.writeUInt16LE(name.length, 22)
    const header = Buffer.concat([Buffer.from('PK\x03\x04', 'latin1'), common, name])
    const tail = Buffer.alloc(14)
    tail.writeUInt32LE(offset, 10)
    central.push(Buffer.concat([Buffer.from('PK\x01\x02\x14\x00', 'latin1'), common, tail, name]))
    local.push(header, body)
    offset += header.length + body.length
  }
  const index = Buffer.concat(central)
  const end = Buffer.alloc(22)
  end.write('PK\x05\x06', 'latin1')
  end.writeUInt16LE(files.length, 8)
  end.writeUInt16LE(files.length, 10)
  end.writeUInt32LE(index.length, 12)
  end.writeUInt32LE(offset, 16)
  return Buffer.concat([...local, index, end])
}

const signedIn = new Map<string, { token: Promise<string>, until: number }>()
/**
 * Access token of an account. The one of the panel is used again for five
 * minutes: an account may only sign in ten times in fifteen.
 */
export async function apiToken(login: string, password: string): Promise<string> {
  const known = signedIn.get(login)
  if (known && known.until > Date.now()) return known.token
  const token = gql<{ login: { accessToken: string } }>(
    'mutation($l: String!, $p: String!) { login(input: { login: $l, password: $p }) { accessToken } }', { l: login, p: password }, undefined, otherAddress())
    .then(d => d.login.accessToken)
  if (login === ADMIN_LOGIN) signedIn.set(login, { token, until: Date.now() + 5 * 60_000 })
  token.catch(() => signedIn.delete(login))
  return token
}

/** Creates a chapter with one page, publishes it and returns its id. */
export async function publishChapter(token: string, work: string, number: number, pages = 1): Promise<string> {
  const { createChapter: { id } } = await gql<{ createChapter: { id: string } }>(
    'mutation($w: ID!, $n: Float!) { createChapter(workId: $w, input: { number: $n }) { id } }', { w: work, n: number }, token)
  const form = new FormData()
  form.set('operations', JSON.stringify({ query: 'mutation($c: ID!, $f: [Upload!]!) { uploadPages(chapterId: $c, files: $f) { id } }', variables: { c: id, f: Array(pages).fill(null) } }))
  form.set('map', JSON.stringify(Object.fromEntries(Array.from({ length: pages }, (_, i) => [i, [`variables.f.${i}`]]))))
  for (let i = 0; i < pages; i++) form.set(String(i), new Blob([new Uint8Array(png(400, 600, [80, 90, 160 + i]))], { type: 'image/png' }), `${i + 1}.png`)
  const res = await fetch(API_URL, { method: 'POST', headers: { authorization: `Bearer ${token}` }, body: form })
  expect((await res.json() as { errors?: unknown }).errors).toBeUndefined()
  await gql('mutation($id: ID!) { publishChapter(id: $id) { id } }', { id }, token)
  return id
}

/** Collects uncaught page errors and console errors (ignores expected HTTP 4xx logs). */
export function trackErrors(page: Page): string[] {
  const errors: string[] = []
  page.on('pageerror', e => errors.push(String(e)))
  page.on('console', (m) => {
    if (m.type() === 'error' && !/status of 4\d\d|favicon/.test(m.text())) errors.push(m.text())
  })
  return errors
}

/** Fails on serious or critical WCAG 2.1 A/AA violations. */
export async function expectAccessible(page: Page, label: string) {
  // contrast is computed from the current opacity: let entry animations
  // (dialogs, menus, toasts fading in) finish first; infinite ones are skipped
  await page.evaluate(() => Promise.all(document.getAnimations()
    .filter(a => a.effect?.getComputedTiming().endTime !== Infinity)
    .map(a => a.finished.catch(() => undefined))))
  const results = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']).analyze()
  const serious = results.violations.filter(v => v.impact === 'serious' || v.impact === 'critical')
  const summary = serious.map(v => `${v.id} (${v.impact}): ${v.help} — ${v.nodes.slice(0, 3).map(n => n.target.join(' ')).join(', ')}`)
  expect(summary, `accessibility violations on ${label}`).toEqual([])
}

/** Confirms the open <dialog> using the given button label. */
export async function confirmDialog(page: Page, label: string) {
  const dialog = page.locator('dialog[open]')
  await dialog.getByRole('button', { name: label }).click()
  await expect(dialog).toHaveCount(0)
}

/** Waits for the next code if this one is about to change: the API accepts one step of difference. */
export async function steadyCode() {
  const left = 30_000 - Date.now() % 30_000
  if (left < 5000) await new Promise(resolve => setTimeout(resolve, left + 100))
}

/** What an authenticator app shows for a key now (RFC 6238), or some steps away. */
export function authenticatorCode(key: string, steps = 0): string {
  const bits = [...key.replace(/\s/g, '')].map(c => 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567'.indexOf(c).toString(2).padStart(5, '0')).join('')
  const secret = Buffer.from(bits.match(/.{8}/g)!.map(b => parseInt(b, 2)))
  const step = Buffer.alloc(8)
  step.writeBigInt64BE(BigInt(Math.floor(Date.now() / 30_000) + steps))
  const tag = createHmac('sha1', secret).update(step).digest()
  return String((tag.readUInt32BE(tag[19]! & 15) & 0x7fffffff) % 1_000_000).padStart(6, '0')
}

const OUTBOX = process.env.E2E_MAIL_OUTBOX ?? join(import.meta.dirname, '../.dev-mail')
/** What `pattern` finds in the last message to the address (needs MAILER=file). */
export function inLastMail(to: string, pattern: RegExp): string | null {
  if (!existsSync(OUTBOX)) return null // made with the first message
  const texts = readdirSync(OUTBOX).sort().map(f => readFileSync(join(OUTBOX, f), 'utf8')).filter(t => t.startsWith(`To: ${to}\n`))
  return texts.at(-1)?.match(pattern)?.[0] ?? null
}
