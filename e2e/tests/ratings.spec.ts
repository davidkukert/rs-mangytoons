import { expect, test } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, E2E_PREFIX, READER_URL } from '../env'
import { apiToken, expectAccessible, gql, publishChapter, registerReader, trackErrors, uniqueName } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required to publish chapters')

test('rating a work and its performance in the panel', async ({ page }) => {
  const errors = trackErrors(page)
  const editor = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  const { createWork: work } = await gql<{ createWork: { id: string, slug: string } }>(
    'mutation($i: CreateWorkInput!) { createWork(input: $i) { id slug } }', { i: { title: uniqueName(`${E2E_PREFIX} `), type: 'MANGA' } }, editor)
  await gql('mutation($id: ID!) { publishWork(id: $id) { id } }', { id: work.id }, editor)
  const chapter = await publishChapter(editor, work.id, 1)
  await publishChapter(editor, work.id, 2)
  const reader = await registerReader()
  const token = await apiToken(reader.login, reader.password)

  await page.goto(`${READER_URL}/entrar`)
  await page.getByLabel('E-mail ou usuário').fill(reader.login)
  await page.getByLabel('Senha', { exact: true }).fill(reader.password)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await page.waitForURL(`${READER_URL}/`)
  await page.setViewportSize({ width: 320, height: 640 })
  await page.goto(`${READER_URL}/obras/${work.slug}`)

  // a chapter comes first
  const rate = page.getByRole('button', { name: /^(Avaliar|Sua nota)/ })
  await rate.click()
  await expect(page.getByRole('dialog').getByText('Leia um capítulo primeiro')).toBeVisible()
  await expectAccessible(page, 'rating before reading')
  await gql('mutation($i: ReadingProgressInput!) { updateReadingProgress(input: $i) { applied } }',
    { i: { chapterId: chapter, pageNumber: 1, completed: true, clientUpdatedAt: new Date().toISOString() } }, token)
  await page.reload()

  // by keyboard, on the smallest screen
  await rate.focus()
  await page.keyboard.press('Enter')
  const panel = page.getByRole('dialog', { name: 'Avaliar' })
  await expect(panel.getByRole('button', { name: /^Nota / })).toHaveCount(10)
  await expectAccessible(page, 'rating panel')
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320)
  await panel.getByRole('button', { name: 'Nota 8 de 10' }).press('Enter')
  await expect(rate).toHaveText('Sua nota: 8')
  await expect(rate).toBeFocused()

  // change, remove and rate again; it is kept
  await rate.click()
  await expect(page.getByRole('button', { name: 'Nota 8 de 10' })).toHaveAttribute('aria-pressed', 'true')
  await page.getByRole('button', { name: 'Remover minha nota' }).click()
  await expect(rate).toHaveText('Avaliar')
  await rate.click()
  await page.getByRole('button', { name: 'Nota 9 de 10' }).click()
  await expect(rate).toHaveText('Sua nota: 9')
  await page.reload()
  await expect(rate).toHaveText('Sua nota: 9')

  // the catalog can be sorted by rating
  await page.goto(`${READER_URL}/catalogo`)
  await page.getByLabel('Ordenar').selectOption({ label: 'Mais bem avaliadas' })
  await expect(page).toHaveURL(/ordem=TOP_RATED/)
  await expect(page.getByRole('link', { name: 'Jardim de Neon' })).toBeVisible()

  // the panel shows how the work is doing, also on a phone
  await page.goto(`${ADMIN_URL}/entrar`)
  await page.getByLabel('E-mail ou usuário').fill(ADMIN_LOGIN)
  await page.getByLabel('Senha', { exact: true }).fill(ADMIN_PASSWORD)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await page.waitForURL(u => !u.pathname.startsWith('/entrar'))
  await page.goto(`${ADMIN_URL}/obras/${work.id}`)
  await page.getByRole('tab', { name: 'Desempenho' }).click()
  const summary = page.getByRole('list', { name: 'Resumo' })
  await expect(summary).toContainText('9,0')
  await expect(summary).toContainText('1 nota · leitores veem a partir de 5')
  const table = page.getByRole('table', { name: 'Leitura por capítulo' })
  await expect(table.getByRole('row').filter({ hasText: 'Capítulo 1' })).toContainText('1 (100%)')
  await expect(page.getByRole('region', { name: 'Distribuição das notas' }).getByRole('listitem').nth(1)).toContainText('Nota 9: 1 leitor')
  await expectAccessible(page, 'work performance on a phone')
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320)
  await page.setViewportSize({ width: 1366, height: 768 })
  await expectAccessible(page, 'work performance')
  expect(errors).toEqual([])
})
