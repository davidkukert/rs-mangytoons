import { expect, test, type Page, type Route } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, READER_URL } from '../env'
import { apiToken, expectAccessible, gql, publishChapter, registerReader, uniqueName } from '../helpers'

test.use({ viewport: { width: 320, height: 640 } })

/** The connection stays open and nothing ever comes. */
async function hang(page: Page, operation = '') {
  const only = (r: Route) => (r.request().postData()?.includes(`query ${operation}`) ? undefined : r.fallback())
  await page.route('**/graphql', only)
  return () => page.unroute('**/graphql', only)
}

async function signIn(page: Page, login: string, password: string) {
  await page.goto(`${READER_URL}/entrar`)
  await page.getByLabel('E-mail ou usuário').fill(login)
  await page.getByLabel('Senha', { exact: true }).fill(password)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await page.waitForURL(u => !u.pathname.startsWith('/entrar'))
}
/** Leaves for another app and comes back. */
const comeBack = (page: Page) => page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')))

// with a filter, the catalog never comes drawn by the server
const CATALOG = `${READER_URL}/catalogo?ordem=POPULAR`

test('a connection that hangs is given up, and can be tried again', async ({ page }) => {
  await page.clock.install()
  const back = await hang(page, 'Catalog')
  await page.goto(CATALOG)
  await expect(page.getByRole('main').getByText('Carregando…').or(page.locator('[aria-busy=true], .ui-skeleton').first()).first()).toBeVisible()
  await page.clock.runFor(21_000)
  const main = page.getByRole('main')
  await expect(main.getByText('A resposta demorou demais.')).toBeVisible()
  await expectAccessible(page, 'answer that never came')
  await back()
  await main.getByRole('button', { name: 'Tentar novamente' }).click()
  await expect(main.locator('a[href^="/obras/"]').first()).toBeVisible()
})

test('a known account opens without waiting for a server that hangs', async ({ page }) => {
  const reader = await registerReader()
  await signIn(page, reader.login, reader.password)
  await hang(page)
  await page.goto(`${READER_URL}/downloads`)
  await expect(page.getByRole('heading', { name: 'Downloads' })).toBeVisible({ timeout: 8000 })
})

test('what failed loads by itself when the person comes back', async ({ page }) => {
  await page.route('**/graphql', r => r.abort())
  await page.goto(CATALOG)
  const main = page.getByRole('main')
  await expect(main.getByText('Serviço indisponível').first()).toBeVisible()
  await page.unroute('**/graphql')
  await comeBack(page)
  await expect(main.locator('a[href^="/obras/"]').first()).toBeVisible()
  await expect(main.getByText('Serviço indisponível')).toHaveCount(0)
})

test('an interrupted chapter goes on from where it stopped', async ({ page }) => {
  test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required to publish chapters')
  const token = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  const { createWork: work } = await gql<{ createWork: { id: string, slug: string } }>(
    'mutation($t: String!) { createWork(input: { title: $t, type: MANGA }) { id slug } }', { t: uniqueName('Pausa ') }, token)
  await publishChapter(token, work.id, 1, 6)
  await gql('mutation($id: ID!) { publishWork(id: $id) { id } }', { id: work.id }, token)
  const reader = await registerReader()
  await gql('mutation($u: String!) { grantCourtesy(username: $u, days: 30, note: "") }', { u: reader.login }, token)
  await signIn(page, reader.login, reader.password)

  // the server goes away in the middle
  const asked: string[] = []
  let away = true
  await page.route(/\/downloads\/[0-9a-f-]{36}\/\d+/, async (r) => {
    const number = new URL(r.request().url()).pathname.split('/').pop()!
    if (away && Number(number) > 4) return r.fulfill({ status: 503 })
    asked.push(number)
    return r.continue()
  })
  await page.goto(`${READER_URL}/obras/${work.slug}`)
  await page.getByRole('button', { name: 'Baixar: Capítulo 1' }).click()
  await expect.poll(() => asked.length).toBe(4)
  await page.goto(`${READER_URL}/downloads`)
  await expect(page.getByText('A conexão falhou.')).toBeVisible()
  // opened again: only what is missing is asked for
  away = false
  await comeBack(page)
  await expect(page.getByText(/1 capítulo neste aparelho/)).toBeVisible()
  expect(asked.sort()).toEqual(['1', '2', '3', '4', '5', '6'])
  await page.getByRole('link', { name: 'Capítulo 1' }).click()
  await expect(page.locator('[data-page="1"] img')).toBeVisible()
  await gql('mutation($id: ID!) { deleteWork(id: $id) { id } }', { id: work.id }, token)
})

test('the panel explains that the server is away, and opens where the person was', async ({ page }) => {
  test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required to open the panel')
  await page.goto(`${ADMIN_URL}/entrar`)
  await page.getByLabel('E-mail ou usuário').fill(ADMIN_LOGIN)
  await page.getByLabel('Senha', { exact: true }).fill(ADMIN_PASSWORD)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await page.waitForURL(u => !u.pathname.startsWith('/entrar'))

  await page.route('**/graphql', r => r.abort())
  await page.goto(`${ADMIN_URL}/obras`)
  await expect(page.getByText('O servidor não respondeu')).toBeVisible()
  await expect(page.getByLabel('Senha', { exact: true })).toHaveCount(0)
  await expectAccessible(page, 'panel without a server')
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320)
  await page.getByRole('button', { name: 'Tentar novamente' }).click()
  await expect(page.getByRole('button', { name: 'Tentar novamente' })).toBeEnabled()
  await page.unroute('**/graphql')
  await comeBack(page)
  await page.waitForURL(`${ADMIN_URL}/obras`)
  await expect(page.getByRole('heading', { name: 'Obras', level: 1 })).toBeVisible()
})
