import { createHash } from 'node:crypto'
import { mkdirSync, writeFileSync } from 'node:fs'
import { expect, test, type APIRequestContext, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, READER_URL } from '../env'
import { FIXTURE_DIR, MEDIA_ORIGIN, SEARCH_TERM, SESSION_KEYS, fixturePath, requestKey, type Fixture, type FixtureApp } from './fixtures'

/**
 * Records the API traffic of the screens covered by the visual tests.
 * Needs the development stack with the seed (API + both frontends), e.g.:
 *   E2E_VISUAL_RECORD=1 npx playwright test -c playwright.visual.config.ts --project record
 * Tokens, e-mails and signed media URLs are replaced before saving.
 */
class Recorder {
  responses: Record<string, unknown> = {}
  now = Date.now()

  attach(page: Page) {
    page.on('response', async (res) => {
      const req = res.request()
      if (req.method() !== 'POST' || !req.url().endsWith('/graphql')) return
      try {
        this.responses[requestKey(req.postData())] = await res.json()
      }
      catch {
        // aborted navigation: the next visit records it again
      }
    })
  }

  async save(app: FixtureApp, pages: Record<string, string>, storage: Record<string, string>, request: APIRequestContext) {
    const media: Record<string, string> = {}
    const urls = new Map<string, string>()
    let emails = 0
    const scrub = async (value: unknown, key = ''): Promise<unknown> => {
      if (Array.isArray(value)) return Promise.all(value.map(v => scrub(v)))
      if (value && typeof value === 'object') {
        const out: Record<string, unknown> = {}
        for (const [k, v] of Object.entries(value)) out[k] = await scrub(v, k)
        return out
      }
      if (typeof value !== 'string') return value
      if (/token/i.test(key)) return 'fixture-token'
      if (/email/i.test(key)) return `usuario${++emails}@example.local`
      if (key === 'url' && /^https?:\/\//.test(value)) {
        const plain = value.split('?')[0]!
        let name = urls.get(plain)
        if (!name) {
          const res = await request.get(value)
          expect(res.ok(), `media ${plain}`).toBeTruthy()
          const type = res.headers()['content-type'] ?? 'application/octet-stream'
          const ext = plain.match(/\.(\w+)$/)?.[1] ?? 'bin'
          name = `${createHash('sha1').update(plain).digest('hex').slice(0, 16)}.${ext}`
          writeFileSync(new URL(`media/${name}`, FIXTURE_DIR), await res.body())
          media[name] = type
          urls.set(plain, name)
        }
        return `${MEDIA_ORIGIN}/${name}`
      }
      return value
    }
    mkdirSync(new URL('media/', FIXTURE_DIR), { recursive: true })
    const responses = await scrub(this.responses) as Record<string, unknown>
    const fixture: Fixture = { now: this.now, storage, pages, responses, media }
    writeFileSync(fixturePath(app), `${JSON.stringify(fixture, null, 2)}\n`)
  }
}

async function settle(page: Page) {
  await page.waitForLoadState('networkidle')
  await page.waitForTimeout(300)
}

test.describe.configure({ mode: 'serial' })

test('record the reader screens', async ({ page, request }) => {
  const rec = new Recorder()
  rec.attach(page)
  await page.goto(`${READER_URL}/`)
  await settle(page)
  // header search suggestions (visual/screens.visual.ts types the same term)
  await page.locator('#busca').fill(SEARCH_TERM)
  await expect(page.getByRole('option').first()).toBeVisible()
  await settle(page)
  await page.goto(`${READER_URL}/sobre`)
  await settle(page)
  await page.goto(`${READER_URL}/colecoes`)
  await settle(page)
  await page.goto(`${READER_URL}/calendario`)
  await settle(page)
  await page.goto(`${READER_URL}/catalogo?vista=lista&ordem=TITLE_ASC`)
  await settle(page)
  await page.goto(`${READER_URL}/catalogo`)
  await settle(page)
  const work = await page.locator('a[href^="/obras/"]').first().getAttribute('href')
  expect(work).toBeTruthy()
  await page.goto(`${READER_URL}${work}`)
  await settle(page)
  const chapter = await page.locator('a[href^="/ler/"]').first().getAttribute('href')
  expect(chapter).toBeTruthy()
  await page.goto(`${READER_URL}${chapter}`)
  await settle(page)
  await rec.save('reader', { home: '/', catalog: '/catalogo', 'catalog-list': '/catalogo?vista=lista&ordem=TITLE_ASC', work: work!, chapter: chapter!, about: '/sobre', collections: '/colecoes', calendar: '/calendario' }, {}, request)
})

test('record the admin screens', async ({ page, request }) => {
  expect(ADMIN_PASSWORD, 'set E2E_ADMIN_LOGIN / E2E_ADMIN_PASSWORD').not.toBe('')
  await page.goto(`${ADMIN_URL}/entrar`)
  await page.getByLabel('E-mail ou usuário').fill(ADMIN_LOGIN)
  await page.getByLabel('Senha').fill(ADMIN_PASSWORD)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await page.waitForURL(url => !url.pathname.startsWith('/entrar'))
  const stored = JSON.parse(await page.evaluate(k => localStorage.getItem(k) ?? 'null', SESSION_KEYS.admin)) as Record<string, string> | null
  expect(stored).not.toBeNull()
  const session = JSON.stringify({ ...stored, accessToken: 'fixture-token', refreshToken: 'fixture-token' })

  // record only after signing in (the login mutation carries real tokens)
  const rec = new Recorder()
  rec.attach(page)
  await page.goto(`${ADMIN_URL}/`)
  await settle(page)
  await page.goto(`${ADMIN_URL}/obras`)
  await settle(page)
  const work = await page.locator('main a[href^="/obras/"]:not([href="/obras/nova"])').first().getAttribute('href')
  expect(work).toBeTruthy()
  await page.goto(`${ADMIN_URL}${work}`)
  await settle(page)
  await page.goto(`${ADMIN_URL}/estatisticas`)
  await settle(page)
  await rec.save('admin', { dashboard: '/', works: '/obras', work: work!, stats: '/estatisticas' }, { [SESSION_KEYS.admin]: session }, request)
})
