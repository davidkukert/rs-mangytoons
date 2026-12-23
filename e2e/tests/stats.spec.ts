import { readFile } from 'node:fs/promises'
import { expect, test } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, E2E_PREFIX, READER_URL } from '../env'
import { apiToken, expectAccessible, gql, publishChapter, trackErrors, uniqueName } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required for admin tests')

test('what visitors read shows up in the statistics, once a day', async ({ page }) => {
  const errors = trackErrors(page)
  const t = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  const title = uniqueName(`${E2E_PREFIX} `)
  const { createWork: work } = await gql<{ createWork: { id: string } }>(
    'mutation($t: String!) { createWork(input: { title: $t, type: MANGA }) { id } }', { t: title }, t)
  const chapter = await publishChapter(t, work.id, 1)
  await publishChapter(t, work.id, 2)
  await gql('mutation($id: ID!) { publishWork(id: $id) { id } }', { id: work.id }, t)

  // the only page is also the last one; coming back counts nothing more
  let sent = 0
  page.on('request', (r) => {
    if (r.postData()?.includes('CountReading')) sent++
  })
  for (let i = 0; i < 2; i++) {
    await page.goto(`${READER_URL}/ler/${chapter}`)
    await expect(page.getByRole('img', { name: 'Página 1 de 1' })).toBeVisible()
    await page.waitForLoadState('networkidle')
    expect(sent).toBe(2)
  }

  await page.goto(`${ADMIN_URL}/estatisticas?obra=${work.id}`)
  await page.getByLabel('E-mail ou usuário').fill(ADMIN_LOGIN)
  await page.getByLabel('Senha').fill(ADMIN_PASSWORD)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await page.waitForURL(url => !url.pathname.startsWith('/entrar'))
  await page.goto(`${ADMIN_URL}/estatisticas?obra=${work.id}`)
  await expect(page.getByRole('heading', { level: 1, name: `Estatísticas: ${title}` })).toBeVisible()
  const table = page.getByRole('table', { name: 'Capítulos' })
  await expect(table.getByRole('row').nth(1)).toContainText('1 (100%)')
  await expect(table.getByRole('row')).toHaveCount(3)
  await expect(page.getByRole('list', { name: 'Resumo' })).toContainText('1 leituras de visitantes')
  await expectAccessible(page, 'admin statistics of a work')

  const download = page.waitForEvent('download')
  await page.getByRole('button', { name: 'Baixar CSV dos capítulos' }).click()
  const file = await download
  expect(file.suggestedFilename()).toBe('capitulos-30-dias.csv')
  expect(await readFile(await file.path(), 'utf8')).toContain(`${title};1;;1;1;0`)

  // the whole site, and a year in weeks
  await page.getByRole('link', { name: 'Todas as obras' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Estatísticas', exact: true })).toBeVisible()
  await expect(page.getByRole('table', { name: 'Obras mais lidas' })).toBeVisible()
  await page.getByRole('radio', { name: '1 ano' }).click()
  await expect(page.getByRole('heading', { name: 'Leituras por semana' })).toBeVisible()
  await page.getByText('Ver tabela').click()
  await expectAccessible(page, 'admin statistics')
  await page.setViewportSize({ width: 320, height: 700 })
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320)
  expect(errors).toEqual([])
})
