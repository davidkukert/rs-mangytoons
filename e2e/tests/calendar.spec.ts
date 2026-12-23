import { expect, test } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, E2E_PREFIX, READER_URL } from '../env'
import { apiToken, expectAccessible, gql, publishChapter, registerReader, trackErrors, uniqueName } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required for admin tests')

async function publishedWork(t: string, genreIds: string[] = []) {
  const { createWork: work } = await gql<{ createWork: { id: string, slug: string, title: string } }>(
    'mutation($t: String!, $g: [ID!]) { createWork(input: { title: $t, type: MANGA, genreIds: $g }) { id slug title } }',
    { t: uniqueName(`${E2E_PREFIX} `), g: genreIds }, t)
  const chapter = await publishChapter(t, work.id, 1)
  await gql('mutation($id: ID!) { publishWork(id: $id) { id } }', { id: work.id }, t)
  return { ...work, chapter }
}
const trash = (t: string, id: string) => gql('mutation($id: ID!) { deleteWork(id: $id) { id } }', { id }, t)

test('readers see when the next chapter comes out once the work shows it', async ({ page }) => {
  const errors = trackErrors(page)
  const t = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  const work = await publishedWork(t)
  const next = await publishChapter(t, work.id, 7)
  await gql('mutation($id: ID!) { unpublishChapter(id: $id) { id } }', { id: next }, t)
  const at = new Date(Date.now() + 48 * 3_600_000).toISOString()
  await gql('mutation($id: ID!, $at: DateTime!) { scheduleChapter(id: $id, at: $at) { id } }', { id: next, at }, t)

  await page.goto(`${READER_URL}/obras/${work.slug}`)
  await expect(page.getByRole('heading', { level: 1, name: work.title })).toBeVisible()
  await expect(page.getByText('Próximo capítulo')).toHaveCount(0)

  // chosen in the panel
  await page.goto(`${ADMIN_URL}/entrar`)
  await page.getByLabel('E-mail ou usuário').fill(ADMIN_LOGIN)
  await page.getByLabel('Senha').fill(ADMIN_PASSWORD)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await page.waitForURL(url => !url.pathname.startsWith('/entrar'))
  await page.goto(`${ADMIN_URL}/obras/${work.id}`)
  await page.getByLabel('Mostrar aos leitores a data dos próximos capítulos').check()
  await page.getByRole('button', { name: /^Salvar/ }).first().click()
  await expect.poll(async () => (await gql<{ work: { showSchedule: boolean } }>('query($id: ID!) { work(id: $id) { showSchedule } }', { id: work.id }, t)).work.showSchedule).toBe(true)

  await page.goto(`${READER_URL}/obras/${work.slug}`)
  await expect(page.getByText('Próximo capítulo (7)')).toContainText('depois de amanhã')
  await expectAccessible(page, 'work with its next chapter')
  await page.goto(`${READER_URL}/`)
  await page.getByRole('link', { name: /nos próximos 7 dias: ver o calendário/ }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Calendário' })).toBeVisible()
  await expect(page.getByRole('listitem').filter({ hasText: work.title })).toContainText('Cap. 7 · ')
  await expectAccessible(page, 'calendar')
  await page.setViewportSize({ width: 320, height: 700 })
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320)
  await trash(t, work.id)
  expect(errors).toEqual([])
})

test('suggestions say why, and stop when the person turns them off', async ({ page }) => {
  const errors = trackErrors(page)
  const t = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  const { createTerm: genre } = await gql<{ createTerm: { id: string } }>(
    'mutation($n: String!) { createTerm(kind: GENRE, input: { name: $n }) { id } }', { n: uniqueName('Gênero E2E ') }, t)
  const read = await publishedWork(t, [genre.id])
  const similar = await publishedWork(t, [genre.id])

  const { login, password } = await registerReader()
  const mine = await apiToken(login, password)
  await gql('mutation($i: ReadingProgressInput!) { updateReadingProgress(input: $i) { applied } }',
    { i: { chapterId: read.chapter, pageNumber: 1, completed: true, clientUpdatedAt: new Date().toISOString() } }, mine)
  await page.goto(`${READER_URL}/entrar`)
  await page.getByLabel('E-mail ou usuário').fill(login)
  await page.getByLabel('Senha', { exact: true }).fill(password)
  await page.getByRole('main').getByRole('button', { name: 'Entrar' }).click()
  await expect(page).not.toHaveURL(/\/entrar/)
  await page.goto(`${READER_URL}/`)
  const rail = page.getByRole('region', { name: 'Para você' })
  await expect(rail.getByRole('listitem').filter({ hasText: similar.title })).toContainText(`Porque você leu ${read.title}`)
  await expectAccessible(page, 'home with suggestions')

  await rail.getByRole('link', { name: /Ajustar/ }).click()
  const box = page.getByLabel('Mostrar “Para você” no início')
  await box.uncheck()
  await expect(page.getByText('Sugestões desligadas').first()).toBeVisible()
  await page.goto(`${READER_URL}/`)
  await expect(page.getByRole('heading', { name: 'Populares' })).toBeVisible()
  await expect(rail).toHaveCount(0)

  await trash(t, read.id)
  await trash(t, similar.id)
  await gql('mutation($id: ID!) { deleteTerm(kind: GENRE, id: $id) { id } }', { id: genre.id }, t)
  expect(errors).toEqual([])
})
