import { expect, type Page } from '@playwright/test'

/** Waits for data, images and web fonts before a screenshot. */
export async function settle(page: Page) {
  await page.waitForLoadState('networkidle')
  await page.evaluate(async () => {
    await document.fonts.ready
    // full-page screenshots must not depend on which lazy images got loaded
    for (const img of document.images) img.loading = 'eager'
    const pending = [...document.images].filter(i => !i.complete)
    await Promise.all(pending.map(i => new Promise((resolve) => {
      i.addEventListener('load', resolve, { once: true })
      i.addEventListener('error', resolve, { once: true })
    })))
  })
}

export async function shot(page: Page, name: string, fullPage = true, maxDiffPixels = 0) {
  await settle(page)
  await expect(page).toHaveScreenshot(`${name}.png`, { fullPage, maxDiffPixels })
}

export const THEMES = ['light', 'dark', 'sepia'] as const
