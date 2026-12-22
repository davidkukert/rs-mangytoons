import { expect, test } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, E2E_PREFIX } from '../env'
import { confirmDialog, expectAccessible, gql, png, trackErrors, uniqueName, zip } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required for admin tests')

const CHAPTERS = 10
const PAGES = 20
/** the width tells which page an image is */
const pageImage = (chapter: number, page: number) => png(40 + page, 60, [20 * chapter, 90, 160])

test('chapter import: review, connection drops, order and schedule', async ({ page }) => {
  const errors = trackErrors(page)
  const { login } = await gql<{ login: { accessToken: string } }>(
    'mutation($l: String!, $p: String!) { login(input: { login: $l, password: $p }) { accessToken } }', { l: ADMIN_LOGIN, p: ADMIN_PASSWORD })
  const { createWork: work } = await gql<{ createWork: { id: string } }>(
    'mutation($i: CreateWorkInput!) { createWork(input: $i) { id } }', { i: { title: uniqueName(`${E2E_PREFIX} `), type: 'MANGA' } }, login.accessToken)
  // the work has chapter 11 already: the import must end up before it
  await gql('mutation($w: ID!) { createVolume(workId: $w, input: { number: 1 }) { id } createChapter(workId: $w, input: { number: 11 }) { id } }', { w: work.id }, login.accessToken)

  await page.goto(`${ADMIN_URL}/obras/${work.id}?aba=conteudo`)
  await page.getByLabel('E-mail ou usuário').fill(ADMIN_LOGIN)
  await page.getByLabel('Senha').fill(ADMIN_PASSWORD)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await page.getByRole('link', { name: 'Importar ZIP ou CBZ' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Importar capítulos' })).toBeVisible()

  // chapters 1 to 9 in a ZIP (names out of order), 10 in a CBZ, and a broken file
  const lot = Array.from({ length: CHAPTERS - 1 }, (_, c) => c + 1).reverse().flatMap(c =>
    Array.from({ length: PAGES }, (_, p) => ({ path: `Volume 1/Cap. ${c} - Parte ${c}/${p + 1}.png`, data: pageImage(c, p + 1) })))
  await page.locator('input[type=file]').setInputFiles([
    { name: 'lote.zip', mimeType: 'application/zip', buffer: zip([...lot, { path: '__MACOSX/Volume 1/._1.png', data: Buffer.from('x') }]) },
    { name: 'Obra 11.cbz', mimeType: 'application/zip', buffer: zip(Array.from({ length: PAGES }, (_, p) => ({ path: `${p + 1}.png`, data: pageImage(10, p + 1) }))) },
    { name: 'quebrado.zip', mimeType: 'application/zip', buffer: Buffer.from('isto não é um zip') },
  ])
  await expect(page.getByRole('alert')).toContainText('quebrado.zip: não foi possível ler')
  const rows = page.getByRole('table').locator('tbody tr')
  await expect(rows).toHaveCount(CHAPTERS)
  await expect(rows.first().getByLabel(/^Número/)).toHaveValue('1')
  await expect(rows.first().getByLabel(/^Título/)).toHaveValue('Parte 1')
  await expect(rows.first().getByLabel(/^Volume/).locator('option:checked')).toHaveText('Vol. 1')

  // the number read from the CBZ exists in the work: fix it before importing
  const start = page.getByRole('button', { name: `Importar ${CHAPTERS} capítulo(s)` })
  await expect(rows.last()).toContainText('A obra já tem este capítulo')
  await expect(start).toBeDisabled()
  await rows.last().getByLabel(/^Número/).fill('10')
  await expect(start).toBeEnabled()
  await expectAccessible(page, 'admin import review')

  // one upload never reaches the API; another does, but its answer is lost
  let uploads = 0
  await page.route('**/graphql', async (route) => {
    if (!route.request().headers()['content-type']?.startsWith('multipart/')) return route.continue()
    uploads++
    if (uploads === 3) return route.abort('connectionreset')
    if (uploads === 6) {
      await route.fetch()
      return route.abort('connectionreset')
    }
    return route.continue()
  })
  await start.click()
  await expect(page.getByText('Importação concluída.').first()).toBeAttached({ timeout: 45_000 })
  expect(uploads).toBe(CHAPTERS + 1)

  const { work: after } = await gql<{ work: { chapters: { nodes: { id: string, number: number, publicationStatus: string, volumeId: string | null }[] } } }>(
    'query($w: ID!) { work(id: $w) { chapters(first: 50, includeHidden: true) { nodes { id number publicationStatus volumeId } } } }', { w: work.id }, login.accessToken)
  const chapters = after.chapters.nodes
  expect(chapters.map(c => c.number)).toEqual(Array.from({ length: CHAPTERS + 1 }, (_, i) => i + 1))
  for (const c of chapters.slice(0, CHAPTERS)) {
    expect(c.publicationStatus).toBe('DRAFT')
    const { chapter } = await gql<{ chapter: { pages: { image: { width: number } }[] } }>('query($id: ID!) { chapter(id: $id) { pages { image { width } } } }', { id: c.id }, login.accessToken)
    expect(chapter.pages.map(p => p.image.width), `chapter ${c.number}`).toEqual(Array.from({ length: PAGES }, (_, p) => 41 + p))
  }
  expect(chapters[0]!.volumeId).not.toBeNull()

  // publish one now, schedule the rest one per week
  const publishing = page.getByRole('region', { name: 'Publicar os importados' })
  await publishing.getByLabel('Publicar agora').check()
  for (let c = 2; c <= CHAPTERS; c++) await publishing.getByRole('checkbox', { name: `Capítulo ${c}`, exact: true }).uncheck()
  await publishing.getByRole('button', { name: 'Publicar 1 capítulo(s)' }).click()
  await confirmDialog(page, 'Publicar')
  await expect(rows.first()).toContainText('Publicado')
  await publishing.getByLabel('Agendar').check()
  await publishing.getByRole('checkbox', { name: /^Capítulo 2/ }).check()
  await publishing.getByRole('checkbox', { name: /^Capítulo 3/ }).check()
  await publishing.getByLabel('Primeiro capítulo').fill('2099-01-05T09:30')
  await expect(publishing).toContainText(/12\/01\/2099,? 09:30/)
  await expectAccessible(page, 'admin import publishing')
  await publishing.getByRole('button', { name: 'Agendar 2 capítulo(s)' }).click()
  await expect(rows.nth(1)).toContainText(/Agendado para 05\/01\/2099/)
  await expect(rows.nth(2)).toContainText(/Agendado para 12\/01\/2099/)
  // the table scrolls inside its box, not the page
  await page.setViewportSize({ width: 320, height: 640 })
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320)
  expect(errors.filter(e => !/ERR_CONNECTION_RESET/.test(e))).toEqual([])
})
