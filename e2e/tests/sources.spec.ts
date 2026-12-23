// needs WORK_SOURCES=pretend in the API
import { expect, test, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, E2E_PREFIX, READER_URL } from '../env'
import { apiToken, confirmDialog, expectAccessible, gql, trackErrors, uniqueName } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required for admin tests')
test.describe.configure({ mode: 'serial' })

const NEW_NAMES = ['Nao Fictional', 'Lighthouses']
let before: { source: string, enabled: boolean }[] = []

async function forget(t: string) {
  const { creators, tags } = await gql<{ creators: { nodes: { id: string, name: string }[] }, tags: { id: string, name: string }[] }>(
    '{ creators(first: 100, search: "Nao Fictional") { nodes { id name } } tags { id name } }', {}, t)
  for (const c of creators.nodes.filter(x => NEW_NAMES.includes(x.name))) await gql('mutation($id: ID!) { deleteCreator(id: $id) { id } }', { id: c.id }, t)
  for (const x of tags.filter(x => NEW_NAMES.includes(x.name))) await gql('mutation($id: ID!) { deleteTerm(kind: TAG, id: $id) { id } }', { id: x.id }, t)
}
const set = (t: string, s: string, e: boolean) => gql('mutation($s: WorkSource!, $e: Boolean!) { setWorkSource(source: $s, enabled: $e) }', { s, e }, t)

test.beforeAll(async () => {
  const t = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  before = (await gql<{ workSources: typeof before }>('{ workSources { source enabled } }', {}, t)).workSources
  for (const s of before) await set(t, s.source, false)
  await forget(t)
})
test.afterAll(async () => {
  const t = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  for (const s of before) await set(t, s.source, s.enabled)
  await forget(t)
})

async function signIn(page: Page, path: string) {
  await page.goto(`${ADMIN_URL}${path}`)
  await page.getByLabel('E-mail ou usuário').fill(ADMIN_LOGIN)
  await page.getByLabel('Senha').fill(ADMIN_PASSWORD)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await expect(page).toHaveURL(new RegExp(`${path}$`))
}
const fits = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)

test('sources are off until someone turns them on', async ({ page }) => {
  const errors = trackErrors(page)
  await signIn(page, '/obras/nova')
  await expect(page.getByLabel('Título *')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Buscar dados' })).toHaveCount(0)

  await page.goto(`${ADMIN_URL}/fontes`)
  await expect(page.getByRole('button', { name: 'Ligar AniList' })).toBeVisible()
  await expectAccessible(page, 'admin data sources')
  for (const name of ['AniList', 'MangaUpdates']) {
    await page.getByRole('button', { name: `Ligar ${name}`, exact: true }).click()
    await expect(page.getByRole('button', { name: `Desligar ${name}` })).toBeVisible()
  }
  await page.setViewportSize({ width: 320, height: 700 })
  expect(await fits(page)).toBe(true)
  expect(errors).toEqual([])
})

test('a new work is filled in from a source', async ({ page }) => {
  const errors = trackErrors(page)
  await signIn(page, '/obras/nova')
  await page.getByRole('button', { name: 'Buscar dados' }).click()
  const dialog = page.getByRole('dialog', { name: 'Buscar dados da obra' })
  const text = dialog.getByLabel('Nome ou link da obra')

  // one out of the air, the other answers
  await text.fill('fora do ar')
  await text.press('Enter')
  await expect(dialog.getByRole('alert')).toContainText('AniList não respondeu')
  await dialog.getByLabel('Fonte').selectOption({ label: 'MangaUpdates' })
  await expect(dialog.getByRole('alert')).toHaveCount(0)
  // a link decides the source
  await text.fill('https://anilist.co/manga/101/x')
  await text.press('Enter')
  await expect(dialog.getByLabel('Fonte')).toHaveValue('ANILIST')
  await expect(dialog.getByRole('list', { name: 'Obras encontradas' })).toContainText('Mangá · 2021 · Em andamento')
  await expect(dialog.locator('.thumb img')).toBeVisible()
  expect(await dialog.locator('.thumb img').evaluate((i: HTMLImageElement) => i.decode().then(() => i.naturalWidth))).toBeGreaterThan(0)
  await expectAccessible(page, 'admin source search')
  await page.setViewportSize({ width: 320, height: 700 })
  expect(await dialog.locator('.ui-dialog-body').evaluate(e => e.scrollWidth <= e.clientWidth)).toBe(true)
  await page.setViewportSize({ width: 1280, height: 800 })

  await dialog.getByRole('button', { name: 'Escolher The Lighthouse Courier' }).click()
  await expect(dialog.getByRole('heading', { name: 'The Lighthouse Courier' })).toBeFocused()
  await expect(dialog.getByLabel('Nao Fictional')).toBeChecked()
  await expect(dialog.getByLabel('Lighthouses')).not.toBeChecked()
  await dialog.getByLabel('Lighthouses').check()
  await expect(dialog.getByAltText('Capa na fonte')).toBeVisible()
  await expect(dialog.getByLabel('Importar a capa')).not.toBeChecked()
  await dialog.getByLabel('Importar a capa').check()
  await expectAccessible(page, 'admin source review')
  await page.setViewportSize({ width: 320, height: 700 })
  expect(await fits(page)).toBe(true)
  expect(await dialog.locator('.ui-dialog-body').evaluate(e => e.scrollWidth <= e.clientWidth)).toBe(true)
  await page.setViewportSize({ width: 1280, height: 800 })
  await dialog.getByRole('button', { name: 'Preencher o formulário' }).click()
  await expect(dialog).toHaveCount(0)

  await expect(page.getByLabel('Título *')).toHaveValue('The Lighthouse Courier')
  await expect(page.getByLabel('Direção de leitura')).toHaveValue('RTL')
  await expect(page.getByRole('list', { name: 'Gêneros selecionados' }).getByRole('listitem')).toHaveCount(2)
  await expect(page.getByRole('list', { name: 'Tags selecionados' })).toContainText('Lighthouses')
  await expect(page.getByRole('list', { name: 'Arte selecionados' })).toContainText('Nao Fictional')
  await expect(page.getByRole('list', { name: 'Autoria selecionados' })).toContainText('Aiko Tanabe')
  await expect(page.getByText('Nova capa: será enviada ao salvar.')).toBeVisible()
  await expect(page.getByLabel('Falta traduzir a sinopse')).toBeChecked()

  const title = uniqueName(`${E2E_PREFIX} `)
  await page.getByLabel('Título *').fill(title)
  await page.getByRole('button', { name: 'Criar rascunho' }).click()
  await expect(page).toHaveURL(/\/obras\/[0-9a-f-]{36}$/)
  await expect(page.getByAltText(`Capa de ${title}`)).toBeVisible()

  // translating clears the notice
  await page.goto(`${ADMIN_URL}/obras`)
  const row = page.getByRole('row', { name: new RegExp(title) })
  await expect(row).toContainText('Falta traduzir a sinopse')
  await row.getByRole('link', { name: title }).click()
  await page.getByLabel('Sinopse', { exact: true }).fill('Um jovem leva cartas entre faróis.')
  await page.getByLabel('Slug').focus()
  await expect(page.getByLabel('Falta traduzir a sinopse')).not.toBeChecked()
  await page.getByRole('button', { name: 'Salvar alterações' }).click()
  await expect(page.getByRole('region', { name: 'Salvar' })).toHaveCount(0)

  // the same work again
  await page.goto(`${ADMIN_URL}/obras/nova`)
  await page.getByRole('button', { name: 'Buscar dados' }).click()
  await text.fill('lighthouse')
  await text.press('Enter')
  await dialog.getByRole('button', { name: 'Escolher The Lighthouse Courier' }).click()
  await expect(dialog.getByText('Esta obra já foi importada.')).toBeVisible()
  await expect(dialog.getByRole('link', { name: title })).toBeVisible()
  expect(errors).toEqual([])
})

test('an existing work is compared, updated and credits its source', async ({ page }) => {
  const errors = trackErrors(page)
  const t = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  const title = uniqueName(`${E2E_PREFIX} `)
  const { createWork: w } = await gql<{ createWork: { id: string, slug: string } }>(
    'mutation($i: CreateWorkInput!) { createWork(input: $i) { id slug } }', { i: { title, type: 'MANGA', synopsis: 'Minha sinopse.', releaseYear: 2020 } }, t)
  await gql('mutation($id: ID!) { publishWork(id: $id) { id } }', { id: w.id }, t)

  await signIn(page, `/obras/${w.id}`)
  await page.getByRole('button', { name: 'Buscar dados' }).click()
  const dialog = page.getByRole('dialog', { name: 'Buscar dados da obra' })
  await dialog.getByLabel('Nome ou link da obra').fill('lighthouse')
  await dialog.getByRole('button', { name: 'Buscar' }).click()
  await dialog.getByRole('button', { name: 'Escolher The Lighthouse Courier' }).click()
  const year = dialog.getByRole('checkbox', { name: 'Ano de lançamento' })
  await expect(year).not.toBeChecked()
  await expect(year).toHaveAccessibleDescription(/2020.*2021/)
  await expect(dialog.getByRole('button', { name: 'Só ligar à fonte' })).toBeVisible()
  await expectAccessible(page, 'admin source comparison')
  await page.setViewportSize({ width: 320, height: 700 })
  expect(await dialog.locator('.ui-dialog-body').evaluate(e => e.scrollWidth <= e.clientWidth)).toBe(true)
  await page.setViewportSize({ width: 1280, height: 800 })
  await year.check()
  await dialog.getByRole('checkbox', { name: 'Gêneros' }).check()
  await dialog.getByRole('button', { name: 'Ligar e levar ao formulário' }).click()
  await expect(dialog).toHaveCount(0)

  await expect(page.getByLabel('Ano de lançamento')).toHaveValue('2021')
  await expect(page.getByLabel('Título *')).toHaveValue(title)
  await expect(page.getByLabel('Sinopse', { exact: true })).toHaveValue('Minha sinopse.')
  await page.getByRole('button', { name: 'Salvar alterações' }).click()
  await expect(page.getByRole('region', { name: 'Salvar' })).toHaveCount(0)
  await page.getByRole('button', { name: 'Comparar com AniList' }).click()
  await expect(dialog.getByRole('checkbox', { name: 'Ano de lançamento' })).toHaveCount(0)
  await expect(dialog.getByRole('button', { name: 'Escolha o que trocar' })).toBeDisabled()
  await dialog.getByRole('button', { name: 'Fechar' }).click()

  // the reader credits the source, until the link is removed
  const reader = await page.context().newPage()
  await reader.goto(`${READER_URL}/obras/${w.slug}`)
  await expect(reader.getByRole('link', { name: 'AniList' })).toHaveAttribute('href', 'https://anilist.co/manga/101')
  await page.getByRole('button', { name: 'Remover a ligação com AniList' }).click()
  await confirmDialog(page, 'Remover')
  await expect(page.getByRole('list', { name: 'Fontes desta obra' })).toHaveCount(0)
  await reader.reload()
  await expect(reader.getByRole('heading', { name: title })).toBeVisible()
  await expect(reader.getByText('Dados da obra:')).toHaveCount(0)
  expect(errors).toEqual([])
})
