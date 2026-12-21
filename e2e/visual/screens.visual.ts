import { expect, test } from '@playwright/test'
import { ADMIN_URL, READER_URL } from '../env'
import { loadFixture, replay } from './fixtures'
import { shot } from './shoot'

/**
 * Main screens of both apps with recorded data (visual/fixtures). Update the
 * fixtures with the recorder when queries change.
 */
const reader = loadFixture('reader')

/**
 * Known rendering noise, in pixels, per screen. On the mobile admin work form
 * the text of one native <select> is antialiased slightly differently in about
 * a third of the runs (~180 px). Remove when phase 8 replaces that form.
 */
const NOISE: Record<string, number> = { 'admin-work': 250 }
const admin = loadFixture('admin')

for (const theme of ['light', 'dark'] as const) {
  for (const [screen, path] of Object.entries(reader.pages)) {
    test(`reader ${screen} ${theme}`, async ({ page }) => {
      await page.addInitScript(t => localStorage.setItem('mt.theme', t), theme)
      const { missing } = await replay(page, 'reader')
      await page.goto(`${READER_URL}${path}`)
      // the chapter reader is a full-screen view: compare the viewport only
      await shot(page, `reader-${screen}-${theme}`, screen !== 'chapter')
      expect(missing, 'requests without a recording').toEqual([])
    })
  }

  for (const [screen, path] of Object.entries(admin.pages)) {
    test(`admin ${screen} ${theme}`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: theme })
      const { missing } = await replay(page, 'admin')
      await page.goto(`${ADMIN_URL}${path}`)
      await shot(page, `admin-${screen}-${theme}`, true, NOISE[`admin-${screen}`] ?? 0)
      expect(missing, 'requests without a recording').toEqual([])
    })
  }
}
