import { test } from '@playwright/test'
import { ADMIN_URL, READER_URL } from '../env'
import { shot, THEMES } from './shoot'

/** Every shared component, in every theme (packages/ui gallery at /_ui). */
for (const theme of THEMES) {
  test(`gallery ${theme}`, async ({ page }) => {
    await page.goto(`${READER_URL}/_ui?tema=${theme}`)
    await shot(page, `gallery-${theme}`)
  })
}

for (const theme of ['light', 'dark'] as const) {
  test(`gallery overlays ${theme}`, async ({ page }) => {
    await page.goto(`${READER_URL}/_ui?tema=${theme}`)
    await page.getByTestId('open-dialog').click()
    await shot(page, `overlay-dialog-${theme}`, false)
    await page.keyboard.press('Escape')
    await page.getByTestId('open-drawer').click()
    await shot(page, `overlay-drawer-${theme}`, false)
    await page.keyboard.press('Escape')
    await page.getByTestId('open-menu').click()
    await shot(page, `overlay-menu-${theme}`, false)
  })
}

test('gallery in the admin (denser controls)', async ({ page }) => {
  await page.goto(`${ADMIN_URL}/_ui?tema=light`)
  await shot(page, 'admin-gallery-light')
})
