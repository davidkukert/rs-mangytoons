import { expect, test, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, E2E_PREFIX, READER_URL } from '../env'
import { apiToken, expectAccessible, gql, registerReader, trackErrors, uniqueName } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required to create works')

async function signIn(page: Page, url: string, login: string, password: string) {
  await page.goto(url)
  await page.getByLabel('E-mail ou usuário').fill(login)
  await page.getByLabel('Senha', { exact: true }).fill(password)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await page.waitForURL(u => !u.pathname.startsWith('/entrar'))
}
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
  await signIn(page, `${READER_URL}/entrar`, reader.login, reader.password)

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
  await signIn(stranger, `${READER_URL}/entrar?next=${encodeURIComponent(new URL(url).pathname)}`, other.login, other.password)
  await expect(stranger.getByRole('heading', { level: 1, name: 'Lista não encontrada' })).toBeAttached()
  await context.close()

  await page.getByRole('button', { name: 'Excluir' }).click()
  await page.getByRole('dialog', { name: 'Excluir a lista?' }).getByRole('button', { name: 'Excluir lista' }).click()
  await expect(page.getByText('Nenhuma lista ainda')).toBeVisible()
  expect(errors).toEqual([])
})

test('public lists: approval, link, report and moderation', async ({ page, browser }) => {
  test.slow()
  const errors = trackErrors(page)
  const editor = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  const word = uniqueName('lodo')
  await gql('mutation($w: String!) { addBannedWord(word: $w) { enabled } }', { w: word }, editor)
  const reader = await registerReader()
  const token = await apiToken(reader.login, reader.password)
  const name = uniqueName('Contos ')
  const { saveList: list } = await gql<{ saveList: { id: string } }>('mutation($t: String!) { saveList(title: $t, description: "Curtos") { id } }', { t: `${name} ${word}` }, token)
  const url = `${READER_URL}/listas/${list.id}`

  await page.setViewportSize({ width: 320, height: 640 })
  await signIn(page, `${READER_URL}/entrar`, reader.login, reader.password)
  await page.goto(url)
  await page.getByRole('button', { name: 'Tornar pública' }).click()
  await expect(page.getByText(/Em análise · /)).toBeVisible()
  await expectAccessible(page, 'list in review')
  expect(await width(page)).toBeLessThanOrEqual(320)

  // someone without an account only sees it after the approval
  const guestContext = await browser.newContext()
  const guest = await guestContext.newPage()
  await guest.goto(url)
  await expect(guest.getByText('Lista não encontrada').first()).toBeVisible()

  const context = await browser.newContext({ viewport: { width: 320, height: 640 } })
  const panel = await context.newPage()
  const panelErrors = trackErrors(panel)
  await signIn(panel, `${ADMIN_URL}/entrar`, ADMIN_LOGIN, ADMIN_PASSWORD)
  await panel.goto(`${ADMIN_URL}/relatos?aba=listas`)
  const card = panel.getByRole('list', { name: 'Listas para moderar' }).locator(':scope > li').filter({ hasText: name })
  await expect(card.locator('mark')).toHaveText(word)
  await expectAccessible(panel, 'list queue on a phone')
  expect(await width(panel)).toBeLessThanOrEqual(320)
  await card.getByRole('button', { name: 'Aprovar' }).click()
  await expect(card).toHaveCount(0)
  await guest.reload()
  await expect(guest.getByRole('heading', { level: 1, name })).toBeVisible()
  await expect(guest.getByRole('link', { name: 'Denunciar' })).toBeVisible()
  await expect(guest.getByRole('button', { name: 'Excluir' })).toHaveCount(0)
  await guestContext.close()

  // the owner reads the answer in the bell
  await page.reload()
  await page.getByRole('button', { name: /^Notificações/ }).click()
  await page.getByRole('link', { name: /Aprovada pela moderação/ }).click()
  await expect(page.getByText(/Pública · /)).toBeVisible()
  await expect(page.getByRole('button', { name: 'Compartilhar' })).toBeVisible()

  // reported by someone else and hidden
  const other = await registerReader()
  const otherContext = await browser.newContext({ viewport: { width: 320, height: 640 } })
  const visitor = await otherContext.newPage()
  await signIn(visitor, `${READER_URL}/entrar?next=${encodeURIComponent(`/listas/${list.id}`)}`, other.login, other.password)
  await visitor.getByRole('button', { name: 'Denunciar' }).click()
  await expectAccessible(visitor, 'reporting a list')
  await visitor.getByRole('dialog').getByRole('button', { name: 'Denunciar' }).click()
  await expect(visitor.getByText('Denunciada', { exact: true })).toBeVisible()
  await otherContext.close()
  await panel.reload()
  await expect(card.getByText('Ofensa: 1 denúncia')).toBeVisible()
  await card.getByRole('button', { name: 'Ocultar' }).click()
  await expect(card).toHaveCount(0)
  await panel.getByLabel('Mostrar').selectOption('Ocultas')
  await expect(card.getByRole('button', { name: 'Restaurar' })).toBeVisible()
  await page.reload()
  await expect(page.getByText(/Oculta pela moderação · /)).toBeVisible()
  await expect(page.getByRole('button', { name: 'Tornar privada' })).toHaveCount(0)

  await panel.goto(`${ADMIN_URL}/relatos?aba=regras`)
  await expect(panel.getByRole('button', { name: 'Desligar listas públicas' })).toBeVisible()
  await expect(panel.getByRole('tab', { name: 'Regras' })).toBeInViewport({ ratio: 0.9 })
  await expectAccessible(panel, 'rules with public lists')
  await gql('mutation($w: String!) { removeBannedWord(word: $w) { enabled } }', { w: word }, editor)
  expect(errors).toEqual([])
  expect(panelErrors).toEqual([])
  await context.close()
})
