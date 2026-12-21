import { expect, test, type Page } from '@playwright/test'
import { ADMIN_URL, READER_URL } from '../env'
import { loadFixture, replay, SEARCH_TERM } from './fixtures'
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

/** The viewer has its own appearance (dark by default): follow the theme under test. */
function viewerSetup(theme: string) {
  localStorage.setItem('mt.reader', JSON.stringify({ appearance: theme }))
  localStorage.setItem('mt.reader.hint', '1')
}

/** The viewer bars hide after a few seconds: the pointer over them keeps them on screen. */
async function pinViewerBars(page: Page) {
  const top = page.locator('.topbar')
  await expect(top).toBeVisible()
  await top.hover({ position: { x: 300, y: 20 } })
}

for (const theme of ['light', 'dark'] as const) {
  for (const [screen, path] of Object.entries(reader.pages)) {
    test(`reader ${screen} ${theme}`, async ({ page }) => {
      await page.addInitScript(t => localStorage.setItem('mt.theme', t), theme)
      if (screen === 'chapter') await page.addInitScript(viewerSetup, theme)
      const { missing } = await replay(page, 'reader')
      await page.goto(`${READER_URL}${path}`)
      if (screen === 'chapter') await pinViewerBars(page)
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

for (const theme of ['light', 'dark'] as const) {
  test(`reader header menus ${theme}`, async ({ page }) => {
    await page.addInitScript(t => localStorage.setItem('mt.theme', t), theme)
    const { missing } = await replay(page, 'reader')
    await page.goto(`${READER_URL}/`)
    await expect(page.getByRole('heading', { name: 'Novos capítulos' })).toBeVisible()
    // search suggestions (below 1024px the field opens in a dialog)
    const searchButton = page.getByRole('button', { name: 'Buscar obras' })
    const viaDialog = await searchButton.isVisible()
    if (viaDialog) await searchButton.click()
    await page.getByRole('combobox', { name: 'Buscar obras' }).fill(SEARCH_TERM)
    await expect(page.getByRole('option').first()).toBeVisible()
    await shot(page, `reader-search-${theme}`, false)
    // Esc closes the suggestions, clears the text and (mobile) closes the dialog
    await page.keyboard.press('Escape')
    await page.keyboard.press('Escape')
    if (viaDialog) await page.keyboard.press('Escape')
    // theme menu (visitors)
    await page.getByRole('button', { name: 'Tema' }).click()
    await expect(page.getByRole('menu')).toBeVisible()
    await shot(page, `reader-theme-menu-${theme}`, false)
    expect(missing, 'requests without a recording').toEqual([])
  })
}

for (const theme of ['light', 'dark'] as const) {
  test(`reader catalog filters ${theme}`, async ({ page }, info) => {
    test.skip(info.project.name === 'desktop', 'the sidebar is part of the catalog screen on desktop')
    await page.addInitScript(t => localStorage.setItem('mt.theme', t), theme)
    const { missing } = await replay(page, 'reader')
    await page.goto(`${READER_URL}/catalogo`)
    await expect(page.getByText(/\d+ obras? encontradas?/)).toBeVisible()
    await page.getByRole('button', { name: /^Filtros/ }).click()
    await expect(page.getByRole('dialog', { name: 'Filtros' })).toBeVisible()
    await shot(page, `reader-catalog-filters-${theme}`, false)
    expect(missing, 'requests without a recording').toEqual([])
  })
}

for (const theme of ['light', 'dark'] as const) {
  test(`reader viewer settings ${theme}`, async ({ page }) => {
    await page.addInitScript(viewerSetup, theme)
    const { missing } = await replay(page, 'reader')
    await page.goto(`${READER_URL}${reader.pages.chapter}`)
    await pinViewerBars(page)
    await page.getByRole('button', { name: 'Ajustes' }).click()
    await expect(page.getByRole('dialog', { name: 'Ajustes de leitura' })).toBeVisible()
    await shot(page, `reader-viewer-settings-${theme}`, false)
    expect(missing, 'requests without a recording').toEqual([])
  })
}

for (const theme of ['light', 'dark'] as const) {
  test(`reader account screens ${theme}`, async ({ page }) => {
    await page.addInitScript(t => localStorage.setItem('mt.theme', t), theme)
    const { missing } = await replay(page, 'reader')
    await page.goto(`${READER_URL}/entrar`)
    await expect(page.getByRole('heading', { level: 1, name: 'Entrar' })).toBeVisible()
    await shot(page, `reader-sign-in-${theme}`, false)
    // sign up with field errors and the strength meter
    await page.goto(`${READER_URL}/cadastro`)
    await page.getByLabel('E-mail').fill('ana@')
    await page.getByLabel('Senha', { exact: true }).fill('lua-cheia-2026')
    await page.getByRole('button', { name: 'Criar conta' }).click()
    await expect(page.getByText('Força da senha: Boa')).toBeVisible()
    await page.mouse.move(0, 0)
    await shot(page, `reader-sign-up-${theme}`, true)
    expect(missing, 'requests without a recording').toEqual([])
  })
}
