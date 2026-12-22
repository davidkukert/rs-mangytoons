import { expect, test } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, API_URL, E2E_PREFIX, READER_URL } from '../env'
import { expectAccessible, gql, png, registerReader, trackErrors, uniqueName } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required to publish chapters')

async function signIn(login: string, password: string): Promise<string> {
  const d = await gql<{ login: { accessToken: string } }>(
    'mutation($l: String!, $p: String!) { login(input: { login: $l, password: $p }) { accessToken } }', { l: login, p: password })
  return d.login.accessToken
}

/** Creates a chapter with one page and publishes it. */
async function publish(token: string, work: string, number: number) {
  const { createChapter: { id } } = await gql<{ createChapter: { id: string } }>(
    'mutation($w: ID!, $n: Float!) { createChapter(workId: $w, input: { number: $n }) { id } }', { w: work, n: number }, token)
  const form = new FormData()
  form.set('operations', JSON.stringify({ query: 'mutation($c: ID!, $f: [Upload!]!) { uploadPages(chapterId: $c, files: $f) { id } }', variables: { c: id, f: [null] } }))
  form.set('map', JSON.stringify({ 0: ['variables.f.0'] }))
  form.set('0', new Blob([new Uint8Array(png(400, 600, [80, 90, 160]))], { type: 'image/png' }), '1.png')
  const res = await fetch(API_URL, { method: 'POST', headers: { authorization: `Bearer ${token}` }, body: form })
  expect((await res.json() as { errors?: unknown }).errors).toBeUndefined()
  await gql('mutation($id: ID!) { publishChapter(id: $id) { id } }', { id }, token)
}

test('new chapters: bell, panel, page, reading and silencing', async ({ page }) => {
  const errors = trackErrors(page)
  const editor = await signIn(ADMIN_LOGIN, ADMIN_PASSWORD)
  const title = uniqueName(`${E2E_PREFIX} `)
  const { createWork: work } = await gql<{ createWork: { id: string, slug: string } }>(
    'mutation($i: CreateWorkInput!) { createWork(input: $i) { id slug } }', { i: { title, type: 'MANGA' } }, editor)
  await gql('mutation($id: ID!) { publishWork(id: $id) { id } }', { id: work.id }, editor)
  const reader = await registerReader()
  const token = await signIn(reader.login, reader.password)

  await page.goto(`${READER_URL}/entrar`)
  await page.getByLabel('E-mail ou usuário').fill(reader.login)
  await page.getByLabel('Senha', { exact: true }).fill(reader.password)
  await page.getByRole('button', { name: 'Entrar' }).click()
  const bell = page.getByRole('banner').getByRole('button', { name: /^Notificações/ })
  await expect(bell).toHaveAccessibleName('Notificações')
  await bell.click()
  const panel = page.getByRole('dialog', { name: /^Notificações/ })
  await expect(panel.getByText('Nenhuma novidade')).toBeVisible()
  await expectAccessible(page, 'empty notifications panel')
  await page.keyboard.press('Escape')
  await expect(panel).toHaveCount(0)
  await expect(bell).toBeFocused()

  // silencing is offered only to who follows the work
  await page.goto(`${READER_URL}/obras/${work.slug}`)
  const mute = page.getByRole('button', { name: 'Silenciar avisos' })
  await expect(page.getByRole('button', { name: 'Favorita' })).toBeVisible()
  await expect(mute).toHaveCount(0)
  await page.getByRole('button', { name: 'Favorita' }).click()
  await expect(mute).toHaveAttribute('aria-pressed', 'false')
  await expect.poll(async () => (await gql<{ myFavorites: { totalCount: number } }>('{ myFavorites { totalCount } }', {}, token)).myFavorites.totalCount).toBe(1)

  // three chapters come out; the count follows when the tab is seen again
  for (const n of [1, 2, 3]) await publish(editor, work.id, n)
  await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')))
  await expect(bell).toHaveAccessibleName('Notificações, 3 não lidas')
  await bell.focus()
  await page.keyboard.press('Enter')
  const notice = panel.getByRole('link', { name: new RegExp(title) })
  await expect(notice).toContainText('3 capítulos novos: 1 a 3')
  await expect(notice).toContainText('Não lida')
  await expectAccessible(page, 'notifications panel')
  await page.setViewportSize({ width: 320, height: 640 })
  await expect(notice).toBeInViewport()
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320)
  expect(await page.locator('.ui-popover').evaluate(e => e.scrollWidth - e.clientWidth)).toBeLessThanOrEqual(0)
  await page.setViewportSize({ width: 1280, height: 720 })

  // the page: same notice, grouped under today; following it opens chapter 1
  await panel.getByRole('link', { name: 'Ver todas' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Notificações' })).toBeVisible()
  const today = page.getByRole('region', { name: 'Hoje' })
  await expect(today.getByRole('link')).toHaveCount(1)
  await expectAccessible(page, 'notifications page')
  await today.getByRole('link').click()
  await expect(page.getByAltText('Página 1 de 1')).toBeVisible()
  await page.goto(`${READER_URL}/notificacoes`)
  await expect(today.getByRole('link')).not.toContainText('Não lida')
  await expect(bell).toHaveAccessibleName('Notificações')

  // reading a chapter found elsewhere marks its notice; the rest at once
  await publish(editor, work.id, 4)
  await publish(editor, work.id, 5)
  const latest = await gql<{ work: { latestChapter: { id: string } } }>('query($id: ID!) { work(id: $id) { latestChapter { id } } }', { id: work.id })
  await page.goto(`${READER_URL}/ler/${latest.work.latestChapter.id}`)
  await expect(page.getByAltText('Página 1 de 1')).toBeVisible()
  await expect.poll(async () => (await gql<{ unreadNotificationCount: number }>('{ unreadNotificationCount }', {}, token)).unreadNotificationCount).toBe(1)
  await page.goto(`${READER_URL}/notificacoes`)
  await expect(bell).toHaveAccessibleName('Notificações, 1 não lida')
  await page.getByRole('main').getByRole('button', { name: 'Marcar tudo como lido' }).click()
  await expect(bell).toHaveAccessibleName('Notificações')
  await expect(page.getByText('Não lida')).toHaveCount(0)

  // silenced: no more notices
  await page.goto(`${READER_URL}/obras/${work.slug}`)
  await mute.click()
  await expect(mute).toHaveAttribute('aria-pressed', 'true')
  await expectAccessible(page, 'work page with notifications silenced')
  await expect.poll(async () => (await gql<{ work: { viewer: { notificationsMuted: boolean } } }>('query($id: ID!) { work(id: $id) { viewer { notificationsMuted } } }', { id: work.id }, token)).work.viewer.notificationsMuted).toBe(true)
  await publish(editor, work.id, 6)
  await page.reload()
  await expect(mute).toHaveAttribute('aria-pressed', 'true')
  await expect(bell).toHaveAccessibleName('Notificações')
  expect(errors).toEqual([])
})
