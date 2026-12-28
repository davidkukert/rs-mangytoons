import { expect, test, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, E2E_PREFIX, READER_URL } from '../env'
import { apiToken, gql, trackErrors, uniqueName } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required to publish a notice')
test.use({ viewport: { width: 412, height: 823 } })

/** How much the content moved by itself since the page opened (CLS). */
async function shifts(page: Page) {
  await page.waitForLoadState('networkidle')
  await page.evaluate(() => document.fonts.ready)
  return page.evaluate(() => new Promise<number>((resolve) => {
    let sum = 0
    new PerformanceObserver((list) => {
      for (const e of list.getEntries() as (PerformanceEntry & { value: number, hadRecentInput: boolean })[]) if (!e.hadRecentInput) sum += e.value
    }).observe({ type: 'layout-shift', buffered: true })
    setTimeout(() => resolve(sum), 500)
  }))
}

test('a page drawn by the server opens with everything in place', async ({ page }) => {
  const errors = trackErrors(page)
  const first = await page.goto(READER_URL)
  test.skip(first?.headers()['x-mt-page'] !== 'drawn', 'only with the server that draws the pages')
  const token = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  const message = uniqueName(`${E2E_PREFIX} `) + ' com um texto comprido o bastante para ocupar mais de uma linha num celular'
  const { saveAnnouncement: notice } = await gql<{ saveAnnouncement: { id: string } }>(
    'mutation($i: AnnouncementInput!) { saveAnnouncement(input: $i) { id } }', { i: { message, tone: 'INFO' } }, token)
  try {
    for (const path of ['/', '/catalogo', '/obras/cafe-na-lua']) {
      await page.goto(`${READER_URL}${path}`)
      await expect(page.getByText(message)).toBeVisible()
      expect(await shifts(page), path).toBeLessThan(0.02)
    }
    // closed once, it doesn't show up again, not even for a moment
    await page.getByRole('button', { name: 'Fechar aviso' }).click()
    await page.reload()
    expect(await shifts(page), 'after closing the notice').toBeLessThan(0.02)
    await expect(page.getByText(message)).toHaveCount(0)
  }
  finally {
    await gql('mutation($id: ID!) { deleteAnnouncement(id: $id) }', { id: notice.id }, token)
  }
  expect(errors).toEqual([])
})
