import { createECDH, randomBytes } from 'node:crypto'
import { expect, test, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, READER_URL } from '../env'
import { apiToken, expectAccessible, gql, publishChapter, registerReader, trackErrors, uniqueName } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required to publish chapters')
test.use({ viewport: { width: 320, height: 640 } })

type Call = { plugin: string, method: string, options: Record<string, unknown> }
const calls = (page: Page, method: string) => page.evaluate(m => (window as unknown as { calls: Call[] }).calls.filter(c => c.method === m).map(c => c.options), method)

/** The pages as the Android app shows them: with its bridge in the window. */
async function insideApp(page: Page) {
  const key = createECDH('prime256v1')
  key.generateKeys()
  const push = {
    endpoint: `https://fcm.googleapis.com/fcm/send/${uniqueName('app')}`,
    p256dh: key.getPublicKey('base64url'),
    auth: randomBytes(16).toString('base64url'),
  }
  await page.addInitScript((push) => {
    const calls: Call[] = []
    const answers: Record<string, unknown> = { pushAllowed: { allowed: true }, pushOn: push, openedAt: {}, saveFile: { saved: true } }
    Object.assign(window, {
      calls,
      Capacitor: {
        isNativePlatform: () => true,
        nativePromise: async (plugin: string, method: string, options: Record<string, unknown>) => {
          calls.push({ plugin, method, options })
          return answers[method]
        },
      },
    })
  }, push)
}

const details = { version: '99.1.0', file: 'mangytoons-99.1.0.apk', size: 9_437_184, sha256: 'ab'.repeat(32) }
/** The page as built for the app, or as served by a site that offers it: changed before its code runs. */
async function built(page: Page, how: { appVersion?: string, offers?: string }) {
  await page.route('**/app/release.json', route => route.fulfill({ json: details }))
  await page.addInitScript((how) => {
    document.addEventListener('readystatechange', () => {
      if (document.readyState !== 'interactive') return
      if (how.appVersion) (window as unknown as { __NUXT__: { config: { public: { appVersion: string } } } }).__NUXT__.config.public.appVersion = how.appVersion
      if (!how.offers) return
      // the web image leaves an empty one
      document.querySelector('meta[name="mt-app"]')?.remove()
      document.head.append(Object.assign(document.createElement('meta'), { name: 'mt-app', content: how.offers }))
    })
  }, how)
}
const answerMinimum = (page: Page, version: () => string | null) => page.route('**/graphql', async (route) => {
  if (!route.request().postData()?.includes('query AppMinVersion')) return route.fallback()
  await route.fulfill({ json: { data: { appMinVersion: version() } } })
})

test('the site offers the app only when it has the file', async ({ page }) => {
  const errors = trackErrors(page)
  await page.goto(`${READER_URL}/aplicativo`)
  await expect(page.getByText('O aplicativo ainda não está disponível')).toBeVisible()
  await expect(page.getByRole('link', { name: 'Aplicativo Android' })).toHaveCount(0)
  await expectAccessible(page, 'app not offered')

  await built(page, { offers: details.version })
  await page.goto(READER_URL)
  await page.getByRole('link', { name: 'Aplicativo Android' }).click()
  await expect(page.getByRole('link', { name: 'Baixar a versão 99.1.0' })).toHaveAttribute('href', '/app/mangytoons-99.1.0.apk')
  await expect(page.getByText('9 MB')).toBeVisible()
  await expect(page.getByText(details.sha256)).toBeVisible()
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320)
  for (const theme of ['light', 'dark', 'sepia']) {
    await page.evaluate(t => localStorage.setItem('mt.theme', t), theme)
    await page.reload()
    await expect(page.getByText(details.sha256)).toBeVisible()
    await expectAccessible(page, `app page, ${theme}`)
  }
  expect(errors).toEqual([])
})

test('an old app tells about the new one, and stops when it is too old', async ({ page }) => {
  const errors = trackErrors(page)
  let minimum: string | null = null
  await insideApp(page)
  await answerMinimum(page, () => minimum)
  await built(page, { appVersion: '0.8.0' })
  await page.goto(READER_URL)
  const notice = page.getByRole('region', { name: 'Versão nova do aplicativo' })
  await expect(notice.getByRole('link', { name: 'Baixar a 99.1.0' })).toHaveAttribute('href', /\/aplicativo$/)
  await expectAccessible(page, 'new version of the app')
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320)
  await notice.getByRole('button', { name: 'Agora não' }).click()
  await expect(notice).toHaveCount(0)
  await page.reload()
  await expect(page.getByRole('heading').first()).toBeVisible()
  await expect(notice).toHaveCount(0)

  minimum = '0.8.1'
  await page.reload()
  const stop = page.getByRole('dialog', { name: 'Atualize o aplicativo' })
  await expect(stop).toBeVisible()
  await expect(stop.getByRole('link', { name: 'Baixar a versão 99.1.0' })).toBeFocused()
  await page.keyboard.press('Escape')
  await page.keyboard.press('Escape')
  await expect(stop).toBeVisible()
  await expectAccessible(page, 'app too old')
  // a site that hangs doesn't hold what the API says
  await page.route('**/app/release.json', () => undefined)
  await page.reload()
  await expect(stop).toBeVisible()
  await expect(stop.getByText('Instale a versão nova')).toBeVisible()
  // what was downloaded opens without internet
  await page.evaluate(() => Object.defineProperty(navigator, 'onLine', { get: () => false }))
  await page.addInitScript(() => Object.defineProperty(navigator, 'onLine', { get: () => false }))
  await page.reload()
  await expect(page.getByRole('main')).toBeVisible()
  await expect(stop).toHaveCount(0)
  expect(errors).toEqual([])
})

test('the panel chooses the oldest app that works', async ({ page }) => {
  const errors = trackErrors(page)
  await page.goto(`${ADMIN_URL}/entrar`)
  await page.getByLabel('E-mail ou usuário').fill(ADMIN_LOGIN)
  await page.getByLabel('Senha', { exact: true }).fill(ADMIN_PASSWORD!)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await page.waitForURL(u => !u.pathname.startsWith('/entrar'))
  await page.goto(`${ADMIN_URL}/seguranca`)
  const box = page.getByRole('region', { name: 'Aplicativo Android' })
  const save = async (version: string) => {
    await box.getByLabel('Versão mínima').fill(version)
    await box.getByRole('button', { name: 'Salvar' }).click()
  }
  await save('0.7')
  await expect(box.getByText('Use três números, como 0.8.0.')).toBeVisible()
  await save('99.0.0')
  await page.getByRole('alertdialog').or(page.getByRole('dialog')).getByRole('button', { name: 'Exigir' }).click()
  await expect(box.getByText('Esta versão ainda não existe')).toBeVisible()
  await expectAccessible(page, 'minimum version refused')
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320)
  await save('0.1.0')
  await page.getByRole('alertdialog').or(page.getByRole('dialog')).getByRole('button', { name: 'Exigir' }).click()
  await expect(box.getByText('A partir da 0.1.0')).toBeVisible()
  expect(await gql('{ appMinVersion }', {})).toEqual({ appMinVersion: '0.1.0' })
  await save('')
  await expect(box.getByText('Qualquer versão', { exact: true })).toBeVisible()
  expect(errors).toEqual([])
})

test('inside the Android app: nothing on sale, push, sharing and notices', async ({ page }) => {
  const errors = trackErrors(page)
  await insideApp(page)
  const token = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD!)
  const { createWork: work } = await gql<{ createWork: { id: string, slug: string } }>(
    'mutation($t: String!) { createWork(input: { title: $t, type: MANGA }) { id slug } }', { t: uniqueName('App ') }, token)
  const chapter = await publishChapter(token, work.id, 1)
  await gql('mutation($id: ID!) { publishWork(id: $id) { id } }', { id: work.id }, token)

  const reader = await registerReader()
  await page.goto(`${READER_URL}/entrar`)
  await page.getByLabel('E-mail ou usuário').fill(reader.login)
  await page.getByLabel('Senha', { exact: true }).fill(reader.password)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await page.waitForURL(u => !u.pathname.startsWith('/entrar'))

  // the store doesn't allow selling, or pointing to where it is sold
  await page.goto(`${READER_URL}/assinatura`)
  await expect(page.getByText('O aplicativo não vende assinaturas.')).toBeVisible()
  await expect(page.getByText(/R\$|Pix|Mercado Pago|Quem vende/)).toHaveCount(0)
  await expect(page.getByRole('button', { name: /Pagar|renovação/i })).toHaveCount(0)
  await expectAccessible(page, 'subscription in the app')
  // coins from the site work here, and nothing says where to get them
  const seller = { salesEnabled: true, sellerName: 'Loja de Teste', sellerDocument: '529.982.247-25', sellerAddress: 'Rua de Teste, 1', sellerEmail: 'loja@example.com' }
  await gql('mutation($i: BillingSettingsInput!) { saveBillingSettings(input: $i) { salesEnabled } }', { i: seller }, token)
  await gql('mutation($w: ID!) { setPaidChapters(workId: $w, input: { coins: 3, authorized: true }) }', { w: work.id }, token)
  const paid = await publishChapter(token, work.id, 1.5)
  await page.goto(`${READER_URL}/ler/${paid}`)
  await expect(page.getByText('Seu saldo: 0 moedas.')).toBeVisible()
  await expect(page.getByText(/R\$|Pix|[Cc]omprar|assinante/)).toHaveCount(0)
  await gql('mutation($u: String!) { adjustCoins(username: $u, coins: 5, note: "Teste") { total } }', { u: reader.login }, token)
  await page.reload()
  await page.getByRole('button', { name: 'Liberar por 3 moedas' }).click()
  await page.getByRole('button', { name: 'Liberar e ler' }).click()
  await expect(page.locator('[data-page="1"]')).toBeVisible()
  await page.goto(`${READER_URL}/moedas`)
  await expect(page.getByText('O aplicativo não vende moedas.')).toBeVisible()
  await expect(page.getByText(/R\$|Pix|Comprar|Mercado Pago|Quem vende/)).toHaveCount(0)
  await expectAccessible(page, 'coins in the app')

  await gql('mutation($u: String!) { grantCourtesy(username: $u, days: 30, note: "") }', { u: reader.login }, token)
  await page.goto(`${READER_URL}/assinatura`)
  await expect(page.getByRole('heading', { name: 'Você é assinante' })).toBeVisible()
  await expect(page.getByText('O aplicativo não vende assinaturas.')).toHaveCount(0)

  // push: the API takes the address the app gets
  await page.goto(`${READER_URL}/perfil`)
  const notices = page.getByRole('region', { name: 'Notificações' })
  await notices.getByRole('group', { name: 'Capítulos novos do que leio ou favoritei' }).getByLabel('Push').check()
  await expect(notices.getByRole('button', { name: 'Desligar neste aparelho' })).toBeVisible()
  expect((await calls(page, 'pushOn'))[0]!.key).toMatch(/^[\w-]{87}$/)
  // when it opens again, the address is confirmed
  await page.reload()
  await expect.poll(async () => (await calls(page, 'pushOn')).length).toBe(1)
  await notices.getByRole('button', { name: 'Desligar neste aparelho' }).click()
  await expect(notices.getByRole('button', { name: 'Ligar neste aparelho', exact: true })).toBeVisible()
  expect(await calls(page, 'pushOff')).toHaveLength(1)

  // files and sharing go through the phone
  await page.getByRole('button', { name: 'Baixar meus dados' }).click()
  await expect.poll(async () => (await calls(page, 'saveFile')).length).toBe(1)
  expect(JSON.parse((await calls(page, 'saveFile'))[0]!.text as string)).toBeTruthy()
  await page.goto(`${READER_URL}/obras/${work.slug}`)
  await page.getByRole('button', { name: /Compartilhar/ }).click()
  await expect.poll(async () => (await calls(page, 'share'))[0]?.url).toBe(`${READER_URL}/obras/${work.slug}`)

  // touching a notice opens its page, and only pages of the reader
  await page.evaluate(() => window.dispatchEvent(Object.assign(new Event('mtOpen'), { path: '//evil.example' })))
  await page.evaluate(id => window.dispatchEvent(Object.assign(new Event('mtOpen'), { path: `/ler/${id}` })), chapter)
  await expect(page.locator('[data-page="1"] img')).toBeVisible()
  expect(page.url()).toBe(`${READER_URL}/ler/${chapter}`)

  // what was seen leaves the phone: this page, then everything
  expect(await calls(page, 'clearNotices')).toContainEqual({ paths: [`/ler/${chapter}`, `/ler/${chapter}`] })
  await page.goto(`${READER_URL}/obras/${work.slug}`)
  await page.getByRole('button', { name: 'Favorita' }).click()
  await expect(page.getByRole('button', { name: 'Silenciar avisos' })).toBeVisible()
  await publishChapter(token, work.id, 2)
  await page.goto(`${READER_URL}/notificacoes`)
  await page.getByRole('main').getByRole('button', { name: 'Marcar tudo como lido' }).click()
  await expect.poll(() => calls(page, 'clearNotices')).toContainEqual({})

  // no service worker: the files come inside the app
  expect(await page.evaluate(async () => (await navigator.serviceWorker.getRegistrations()).length)).toBe(0)
  await gql('mutation($id: ID!) { deleteWork(id: $id) { id } }', { id: work.id }, token)
  expect(errors).toEqual([])
})
