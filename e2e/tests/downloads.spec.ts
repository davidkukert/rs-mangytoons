import { expect, test, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, READER_URL } from '../env'
import { apiToken, expectAccessible, gql, publishChapter, registerReader, trackErrors, uniqueName } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required to publish chapters')
test.use({ serviceWorkers: 'allow' })

const PHONE = { width: 320, height: 640 }
const width = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth)

async function signIn(page: Page, url: string, login: string, password: string) {
  await page.goto(`${url}/entrar`)
  await page.getByLabel('E-mail ou usuário').fill(login)
  await page.getByLabel('Senha', { exact: true }).fill(password)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await page.waitForURL(u => !u.pathname.startsWith('/entrar'))
}
const kept = (page: Page) => page.evaluate(() => new Promise<number>((resolve, reject) => {
  const req = indexedDB.open('mt-downloads')
  req.onerror = () => reject(req.error)
  req.onsuccess = () => {
    const count = req.result.transaction('pages').objectStore('pages').count()
    count.onsuccess = () => {
      req.result.close()
      resolve(count.result)
    }
  }
}))

test('offline reading: downloading, reading without internet, syncing and leaving', async ({ page, context, browser }) => {
  test.setTimeout(90_000)
  const errors: string[] = []
  page.on('pageerror', e => errors.push(String(e)))
  await page.setViewportSize(PHONE)
  const token = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD!)
  const title = uniqueName('Offline ')
  const { createWork: work } = await gql<{ createWork: { id: string, slug: string } }>(
    'mutation($t: String!) { createWork(input: { title: $t, type: MANGA }) { id slug } }', { t: title }, token)
  const chapters = [await publishChapter(token, work.id, 1), await publishChapter(token, work.id, 2)]
  await gql('mutation($id: ID!) { publishWork(id: $id) { id } }', { id: work.id }, token)

  // only subscribers see the button
  const reader = await registerReader()
  await signIn(page, READER_URL, reader.login, reader.password)
  await page.waitForFunction(async () => (await navigator.serviceWorker.ready).active?.state === 'activated')
  const list = page.getByRole('region', { name: /Capítulos/ })
  await page.goto(`${READER_URL}/obras/${work.slug}`)
  await expect(list.getByRole('link', { name: /Capítulo 1/ })).toBeVisible()
  await expect(list.getByRole('button', { name: /^Baixar/ })).toHaveCount(0)
  await gql('mutation($u: String!) { grantCourtesy(username: $u, days: 30, note: "") }', { u: reader.login }, token)
  await page.reload()
  for (const n of [1, 2]) {
    await list.getByRole('button', { name: `Baixar: Capítulo ${n}` }).click()
    await expect(list.getByRole('button', { name: `Apagar o download: Capítulo ${n}` })).toBeVisible()
  }
  await expectAccessible(page, 'chapter list with downloads')
  expect(await width(page)).toBe(PHONE.width)
  await page.waitForLoadState('networkidle')

  // without internet the app opens again and reads both chapters
  await context.setOffline(true)
  await page.goto(`${READER_URL}/downloads`)
  await expect(page.getByText(/2 capítulos neste aparelho/)).toBeVisible()
  await expectAccessible(page, 'downloads')
  expect(await width(page)).toBe(PHONE.width)
  for (const n of [1, 2]) {
    await page.goto(`${READER_URL}/downloads`)
    await page.getByRole('link', { name: `Capítulo ${n}` }).click()
    const img = page.locator('[data-page="1"] img')
    await expect(img).toBeVisible()
    await expect.poll(() => img.evaluate((i: HTMLImageElement) => i.naturalWidth)).toBe(400)
  }
  // what is not here says so, and leads to what is
  await page.goto(`${READER_URL}/catalogo`)
  await page.getByRole('link', { name: 'Ler o que baixei' }).first().click()
  await expect(page.getByRole('heading', { name: 'Downloads' })).toBeVisible()

  // the internet is back: both chapters count as read
  await context.setOffline(false)
  const mine = await apiToken(reader.login, reader.password)
  await expect.poll(async () => {
    const d = await gql<{ myReadingHistory: { nodes: { chapter: { id: string } }[] } }>('{ myReadingHistory(first: 10) { nodes { chapter { id } } } }', {}, mine)
    return d.myReadingHistory.nodes.map(x => x.chapter.id).sort()
  }, { timeout: 20_000 }).toEqual([...chapters].sort())

  // the panel forbids it in the work: gone from the browser
  const admin = await (await browser.newContext({ viewport: PHONE })).newPage()
  const adminErrors = trackErrors(admin)
  await signIn(admin, ADMIN_URL, ADMIN_LOGIN, ADMIN_PASSWORD!)
  await admin.goto(`${ADMIN_URL}/obras/${work.id}`)
  const box = admin.getByRole('region', { name: 'Leitura offline' })
  await box.getByRole('button', { name: 'Proibir downloads' }).click()
  await expect(box.getByRole('button', { name: 'Permitir downloads' })).toBeVisible()
  await expectAccessible(admin, 'work with downloads forbidden')
  expect(await kept(page)).toBe(2)
  await page.reload()
  await expect(page.getByText('Nenhum capítulo baixado')).toBeVisible()
  expect(await kept(page)).toBe(0)

  // allowed again; signing out leaves nothing
  await box.getByRole('button', { name: 'Permitir downloads' }).click()
  await expect(box.getByRole('button', { name: 'Proibir downloads' })).toBeVisible()
  await page.goto(`${READER_URL}/obras/${work.slug}`)
  await list.getByRole('button', { name: 'Baixar: Capítulo 1' }).click()
  await expect(list.getByRole('button', { name: 'Apagar o download: Capítulo 1' })).toBeVisible()
  await page.getByRole('button', { name: /Conta|Leitora/ }).click()
  await page.getByRole('menuitem', { name: 'Sair' }).click()
  await expect.poll(() => kept(page)).toBe(0)

  await gql('mutation($id: ID!) { deleteWork(id: $id) { id } }', { id: work.id }, token)
  await admin.context().close()
  expect([...errors, ...adminErrors]).toEqual([])
})
