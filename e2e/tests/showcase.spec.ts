import { expect, test, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, E2E_PREFIX, READER_URL } from '../env'
import { apiToken, expectAccessible, gql, trackErrors, uniqueName } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required to manage the showcase')

const fits = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)

// the showcase is shared by the whole site: leave it as it was, even on failure
test.afterEach(async () => {
  const token = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  const d = await gql<{ collections: { id: string, title: string }[], announcements: { id: string, message: string }[] }>(
    '{ collections(first: 50, includeHidden: true) { id title } announcements(all: true) { id message } }', {}, token)
  for (const c of d.collections.filter(c => c.title.startsWith(E2E_PREFIX))) await gql('mutation($id: ID!) { deleteCollection(id: $id) }', { id: c.id }, token)
  for (const a of d.announcements.filter(a => a.message.startsWith(E2E_PREFIX))) await gql('mutation($id: ID!) { deleteAnnouncement(id: $id) }', { id: a.id }, token)
  await gql('mutation { setFeaturedWorks(workIds: []) { id } }', {}, token)
})

test('highlights, collections and notices, from the panel to the home page', async ({ page }) => {
  test.slow()
  const errors = trackErrors(page)
  const title = uniqueName(`${E2E_PREFIX} coleção `)
  const notice = uniqueName(`${E2E_PREFIX} aviso `)
  await page.setViewportSize({ width: 320, height: 640 })
  await page.goto(`${ADMIN_URL}/entrar`)
  await page.getByLabel('E-mail ou usuário').fill(ADMIN_LOGIN)
  await page.getByLabel('Senha', { exact: true }).fill(ADMIN_PASSWORD)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await page.waitForURL(u => !u.pathname.startsWith('/entrar'))

  // highlights: two works, reordered by keyboard
  await page.goto(`${ADMIN_URL}/vitrine`)
  const search = page.getByLabel('Adicionar obra')
  for (const work of ['Café na Lua', 'Jardim de Neon']) {
    await search.fill(work)
    await page.getByRole('button', { name: `Adicionar ${work}` }).click()
  }
  await page.getByRole('button', { name: 'Subir Jardim de Neon' }).focus()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('list', { name: 'Destaques' }).getByRole('listitem').first()).toContainText('Jardim de Neon')
  await expect(page.getByRole('button', { name: 'Subir Jardim de Neon' })).toBeFocused()
  await expectAccessible(page, 'showcase highlights')
  expect(await fits(page)).toBe(true)
  await page.getByRole('button', { name: 'Salvar destaques' }).click()
  await expect(page.getByText('Destaques salvos.')).toBeVisible()

  // a published collection
  await page.getByRole('tab', { name: 'Coleções' }).click()
  await page.getByRole('button', { name: 'Nova coleção' }).click()
  const dialog = page.getByRole('dialog')
  await dialog.getByRole('button', { name: 'Salvar' }).click()
  await expect(dialog.getByText('Dê um título à coleção.')).toBeVisible()
  await dialog.getByLabel('Título').fill(title)
  await dialog.getByLabel('Descrição').fill('Boas portas de entrada.')
  await dialog.getByLabel('Adicionar obra').fill('Dragão')
  await dialog.getByRole('button', { name: /^Adicionar O Último Dragão/ }).click()
  await dialog.getByLabel(/Publicada/).check()
  await expectAccessible(page, 'collection dialog')
  await dialog.getByRole('button', { name: 'Salvar' }).click()
  await expect(dialog).toBeHidden()
  await expect(page.getByRole('list', { name: 'Coleções' }).getByRole('listitem').filter({ hasText: title })).toContainText('1 obra')
  await expectAccessible(page, 'collections')
  expect(await fits(page)).toBe(true)

  // a notice with a link
  await page.getByRole('tab', { name: 'Avisos' }).click()
  await page.getByRole('button', { name: 'Novo aviso' }).click()
  await dialog.getByLabel('Mensagem').fill(notice)
  await dialog.getByLabel('Link (opcional)').fill('javascript:alert(1)')
  await dialog.getByRole('button', { name: 'Salvar' }).click()
  await expect(dialog.getByText(/Use um endereço do site/)).toBeVisible()
  await dialog.getByLabel('Link (opcional)').fill('/catalogo')
  await dialog.getByLabel('Texto do link').fill('Ver o catálogo')
  await expectAccessible(page, 'notice dialog')
  await dialog.getByRole('button', { name: 'Salvar' }).click()
  await expect(page.getByRole('row').filter({ hasText: notice })).toContainText('No ar')
  await expectAccessible(page, 'notices')
  expect(await fits(page)).toBe(true)

  // the home page of the reader
  await page.goto(READER_URL)
  await expect(page.getByRole('region', { name: 'Em destaque' }).getByRole('heading', { level: 2 })).toHaveText('Jardim de Neon')
  await expect(page.getByRole('article', { name: /^1 de 2/ })).toBeVisible()
  const bar = page.getByRole('region', { name: 'Aviso da equipe' })
  await expect(bar).toContainText(notice)
  await expectAccessible(page, 'home with showcase')
  expect(await fits(page)).toBe(true)
  const rail = page.getByRole('region', { name: title })
  await expect(rail.getByRole('link', { name: /O Último Dragão de Jade/ })).toBeVisible()
  await rail.getByRole('link', { name: 'Ver todos' }).click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(title)
  await expect(page.getByText('Boas portas de entrada.')).toBeVisible()
  await expectAccessible(page, 'collection page')

  // the link works, and a closed notice stays closed
  await bar.getByRole('link', { name: 'Ver o catálogo' }).click()
  await expect(page).toHaveURL(/\/catalogo$/)
  await bar.getByRole('button', { name: 'Fechar aviso' }).click()
  await expect(bar).toBeHidden()
  await page.reload()
  // the notices come in the page, when the server draws it, or are asked by the app
  await page.waitForLoadState('networkidle')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Catálogo')
  await expect(bar).toBeHidden()

  await page.goto(`${READER_URL}/colecoes/nao-existe`)
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Coleção não encontrada')
  expect(errors).toEqual([])
})
