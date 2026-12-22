import { expect, test, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, E2E_PREFIX, READER_URL } from '../env'
import { apiToken, expectAccessible, gql, registerReader, trackErrors, uniqueName } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required to create works')

const width = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth)

test('lists: create from a work, organize, edit and delete', async ({ page, browser }) => {
  test.slow()
  const errors = trackErrors(page)
  const editor = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  const titles = [uniqueName(`${E2E_PREFIX} Um `), uniqueName(`${E2E_PREFIX} Dois `)]
  const slugs: string[] = []
  for (const title of titles) {
    const { createWork: w } = await gql<{ createWork: { id: string, slug: string } }>('mutation($i: CreateWorkInput!) { createWork(input: $i) { id slug } }', { i: { title, type: 'MANGA' } }, editor)
    await gql('mutation($id: ID!) { publishWork(id: $id) { id } }', { id: w.id }, editor)
    slugs.push(w.slug)
  }
  const reader = await registerReader()
  await page.setViewportSize({ width: 320, height: 640 })
  await page.goto(`${READER_URL}/entrar`)
  await page.getByLabel('E-mail ou usuário').fill(reader.login)
  await page.getByLabel('Senha', { exact: true }).fill(reader.password)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await page.waitForURL(u => !u.pathname.startsWith('/entrar'))

  // the first list is made with the work in it; the second work goes in by its box
  await page.goto(`${READER_URL}/obras/${slugs[0]}`)
  await page.getByRole('button', { name: 'Adicionar a uma lista' }).click()
  const dialog = page.getByRole('dialog', { name: 'Adicionar a uma lista' })
  await dialog.getByLabel('Criar uma lista com esta obra').fill('Para as férias')
  await dialog.getByRole('button', { name: 'Criar' }).click()
  await expect(dialog.getByRole('checkbox', { name: 'Para as férias 1 obra' })).toBeChecked()
  await expectAccessible(page, 'list picker')
  await dialog.getByRole('button', { name: 'Pronto' }).click()
  await page.goto(`${READER_URL}/obras/${slugs[1]}`)
  await page.getByRole('button', { name: 'Adicionar a uma lista' }).click()
  await dialog.getByRole('checkbox', { name: 'Para as férias' }).check()
  await expect(dialog.getByRole('checkbox', { name: 'Para as férias 2 obras' })).toBeChecked()

  // the library shows it
  await page.goto(`${READER_URL}/biblioteca?aba=listas`)
  await expectAccessible(page, 'library lists')
  expect(await width(page)).toBeLessThanOrEqual(320)
  await page.getByRole('list', { name: 'Suas listas' }).getByRole('link', { name: /Para as férias/ }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Para as férias' })).toBeVisible()
  await expect(page.getByText('Só você vê · 2 obras')).toBeVisible()
  await expectAccessible(page, 'list page')

  // order, kept after reloading
  await page.getByRole('button', { name: 'Organizar' }).click()
  const rows = page.getByRole('list', { name: 'Obras da lista' }).getByRole('listitem')
  await expect(rows.first()).toContainText(titles[0]!)
  const saved = page.waitForResponse(r => (r.request().postData() ?? '').includes('ReorderList'))
  await page.getByRole('button', { name: `Descer ${titles[0]}` }).click()
  await saved
  await expectAccessible(page, 'list organizing')
  expect(await width(page)).toBeLessThanOrEqual(320)
  await page.reload()
  await page.getByRole('button', { name: 'Organizar' }).click()
  await expect(rows.first()).toContainText(titles[1]!)
  await page.getByRole('button', { name: `Remover ${titles[1]}` }).click()
  await expect(rows).toHaveCount(1)

  await page.getByRole('button', { name: 'Editar' }).click()
  const form = page.getByRole('dialog', { name: 'Editar lista' })
  await form.getByLabel('Nome').fill(' ')
  await form.getByRole('button', { name: 'Salvar' }).click()
  await expect(form.getByText('Dê um nome à lista.')).toBeVisible()
  await form.getByLabel('Nome').fill('Só na praia')
  await form.getByLabel('Descrição (opcional)').fill('Leves & <b>curtas</b>')
  await form.getByRole('button', { name: 'Salvar' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Só na praia' })).toBeVisible()
  await expect(page.getByText('Leves & <b>curtas</b>')).toBeVisible()

  // nobody else opens it
  const url = page.url()
  const other = await registerReader()
  const context = await browser.newContext()
  const stranger = await context.newPage()
  await stranger.goto(`${READER_URL}/entrar?next=${encodeURIComponent(new URL(url).pathname)}`)
  await stranger.getByLabel('E-mail ou usuário').fill(other.login)
  await stranger.getByLabel('Senha', { exact: true }).fill(other.password)
  await stranger.getByRole('button', { name: 'Entrar' }).click()
  await expect(stranger.getByRole('heading', { level: 1, name: 'Lista não encontrada' })).toBeAttached()
  await context.close()

  await page.getByRole('button', { name: 'Excluir' }).click()
  await page.getByRole('dialog', { name: 'Excluir a lista?' }).getByRole('button', { name: 'Excluir lista' }).click()
  await expect(page.getByText('Nenhuma lista ainda')).toBeVisible()
  expect(errors).toEqual([])
})
