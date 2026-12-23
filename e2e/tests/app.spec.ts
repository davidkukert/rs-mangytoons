import { createECDH, randomBytes } from 'node:crypto'
import { expect, test, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, READER_URL } from '../env'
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
  await gql('mutation($u: String!) { grantCourtesy(username: $u, days: 30, note: "") }', { u: reader.login }, token)
  await page.reload()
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
