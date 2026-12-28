import { expect, test } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, E2E_PREFIX, READER_URL } from '../env'
import { apiToken, expectAccessible, gql, publishChapter, registerReader, trackErrors, uniqueName } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required to publish chapters')

test('a reported problem, from the reader to the queue and back', async ({ page, browser }) => {
  test.slow()
  const errors = trackErrors(page)
  const editor = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  const title = uniqueName(`${E2E_PREFIX} `)
  const { createWork: work } = await gql<{ createWork: { id: string } }>('mutation($i: CreateWorkInput!) { createWork(input: $i) { id } }', { i: { title, type: 'MANGA' } }, editor)
  await gql('mutation($id: ID!) { publishWork(id: $id) { id } }', { id: work.id }, editor)
  const chapter = await publishChapter(editor, work.id, 1)
  const reader = await registerReader()

  // signed out: an invitation to sign in that comes back to the chapter
  await page.setViewportSize({ width: 320, height: 640 })
  await page.goto(`${READER_URL}/ler/${chapter}`)
  await expect(page.getByAltText('Página 1 de 1')).toBeVisible()
  await page.getByRole('button', { name: 'Ajustes' }).click()
  await page.getByRole('button', { name: 'Relatar problema neste capítulo' }).click()
  const dialog = page.getByRole('dialog', { name: 'Relatar problema' })
  await dialog.getByRole('link', { name: 'Entrar' }).click()
  await page.getByLabel('E-mail ou usuário').fill(reader.login)
  await page.getByLabel('Senha', { exact: true }).fill(reader.password)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await page.waitForURL(`${READER_URL}/ler/${chapter}`)

  // the current page is already chosen
  await page.getByRole('button', { name: 'Ajustes' }).click()
  await page.getByRole('button', { name: 'Relatar problema neste capítulo' }).click()
  await expect(dialog.getByLabel('Onde')).toHaveValue('1')
  await dialog.getByLabel('Outro problema').check()
  await dialog.getByRole('button', { name: 'Enviar relato' }).click()
  await expect(dialog.getByText('Conte o que aconteceu.')).toBeVisible()
  await expectAccessible(page, 'report dialog')
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320)
  await dialog.getByLabel('Detalhes').fill('A página está em outro idioma')
  await dialog.getByRole('button', { name: 'Enviar relato' }).click()
  await expect(dialog).toBeHidden()
  await expect(page.getByText('Relato enviado', { exact: true })).toBeVisible()

  // the queue in the panel, with the count in the menu
  const context = await browser.newContext({ viewport: { width: 320, height: 640 } })
  const panel = await context.newPage()
  const panelErrors = trackErrors(panel)
  await panel.goto(`${ADMIN_URL}/entrar`)
  await panel.getByLabel('E-mail ou usuário').fill(ADMIN_LOGIN)
  await panel.getByLabel('Senha', { exact: true }).fill(ADMIN_PASSWORD)
  await panel.getByRole('button', { name: 'Entrar' }).click()
  await panel.waitForURL(u => !u.pathname.startsWith('/entrar'))
  await panel.getByRole('button', { name: 'Abrir menu' }).click()
  await panel.getByRole('link', { name: /^Relatos\s*\d+ pendentes$/ }).click()
  const card = panel.getByRole('list', { name: 'Capítulos com relatos' }).getByRole('listitem').filter({ hasText: title })
  await expect(card.getByText('Outro, página 1')).toBeVisible()
  await expect(card.getByText('A página está em outro idioma')).toBeVisible()
  await expectAccessible(panel, 'report queue on a phone')
  expect(await panel.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320)
  await panel.setViewportSize({ width: 1366, height: 768 })
  await expectAccessible(panel, 'report queue')
  await expect(card.getByRole('link', { name: /Abrir no editor/ })).toHaveAttribute('href', `/obras/${work.id}/capitulos/${chapter}`)
  await card.getByRole('button', { name: /^Resolvido/ }).click()
  await expect(card).toHaveCount(0)
  await panel.getByLabel('Situação').selectOption('Resolvidos')
  await expect(card.getByRole('button', { name: /^Reabrir/ })).toBeVisible()
  expect(panelErrors).toEqual([])
  await context.close()

  // and the notice for who reported
  await page.goto(`${READER_URL}/notificacoes`)
  const notice = page.getByRole('main').getByRole('link', { name: new RegExp(title) })
  await expect(notice).toContainText('Corrigido: Capítulo 1')
  await expectAccessible(page, 'notice of a resolved report')
  // marked as read while the chapter opens: leaving before the answer would cancel it
  const marked = page.waitForResponse(r => !!r.request().postData()?.includes('MarkNotifications'))
  await notice.click()
  await expect(page.getByAltText('Página 1 de 1')).toBeVisible()
  await marked
  await page.goto(`${READER_URL}/notificacoes`)
  await expect(notice).not.toContainText('Não lida')
  expect(errors).toEqual([])
})
