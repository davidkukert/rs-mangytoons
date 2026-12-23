import { expect, test } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, READER_URL } from '../env'
import { expectAccessible } from '../helpers'

const MOBILE = { width: 390, height: 844 }

test.describe('accessibility (axe, WCAG 2.1 AA) and responsiveness', () => {
  // the design system gallery exists in builds made with NUXT_UI_GALLERY=1 (CI)
  test('design system components in every theme', async ({ page }) => {
    await page.goto(`${READER_URL}/_ui`)
    const built = await page.getByRole('heading', { name: 'Design system' }).waitFor({ timeout: 5000 }).then(() => true, () => false)
    test.skip(!built, 'reader built without NUXT_UI_GALLERY=1')
    for (const theme of ['light', 'dark', 'sepia']) {
      await page.goto(`${READER_URL}/_ui?tema=${theme}`)
      await expect(page.getByRole('heading', { name: 'Design system' })).toBeVisible()
      await expectAccessible(page, `gallery (${theme})`)
      // overlays: dialog, drawer and menu
      for (const id of ['open-dialog', 'open-drawer', 'open-menu']) {
        await page.getByTestId(id).click()
        await expect(page.locator('[role="dialog"], [role="menu"]').first()).toBeVisible()
        await expectAccessible(page, `gallery ${id} (${theme})`)
        await page.keyboard.press('Escape')
        await expect(page.locator('[role="dialog"], [role="menu"]')).toHaveCount(0)
      }
    }
  })

  test('reader pages', async ({ page }) => {
    for (const [path, ready] of [
      ['/', 'Novos capítulos'],
      ['/catalogo', 'Catálogo'],
      ['/obras/jardim-de-neon', 'Jardim de Neon'],
      ['/entrar', 'Entrar'],
      ['/cadastro', 'Criar conta'],
    ] as const) {
      await page.goto(`${READER_URL}${path}`)
      await expect(page.getByRole('heading', { name: ready }).first()).toBeVisible()
      await expectAccessible(page, `reader ${path}`)
    }
  })

  test('reader in the viewer and on a small screen', async ({ page }) => {
    await page.setViewportSize(MOBILE)
    for (const theme of ['light', 'dark', 'sepia']) {
      await page.addInitScript(t => localStorage.setItem('mt.theme', t), theme)
      await page.goto(`${READER_URL}/obras/jardim-de-neon`)
      await expect(page.getByRole('heading', { level: 1, name: 'Jardim de Neon' })).toBeVisible()
      await expectAccessible(page, `work page (${theme}, mobile)`)
    }
    // no horizontal scrolling on small screens
    for (const path of ['/', '/catalogo', '/obras/jardim-de-neon']) {
      await page.goto(`${READER_URL}${path}`)
      await page.waitForLoadState('networkidle')
      const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)
      expect(overflow, `horizontal overflow on ${path}`).toBeLessThanOrEqual(1)
    }
    await page.goto(`${READER_URL}/obras/jardim-de-neon`)
    await page.getByRole('link', { name: 'Começar a ler' }).click()
    await expect(page.getByAltText('Página 1 de 6')).toBeVisible()
    await expectAccessible(page, 'viewer')
  })

  test('admin pages', async ({ page }) => {
    test.skip(!ADMIN_PASSWORD, 'admin credentials not provided')
    await page.goto(`${ADMIN_URL}/entrar`)
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
    await expectAccessible(page, 'admin sign-in')
    await page.getByLabel('E-mail ou usuário').fill(ADMIN_LOGIN)
    await page.getByLabel('Senha').fill(ADMIN_PASSWORD)
    await page.getByRole('button', { name: 'Entrar' }).click()
    await expect(page).not.toHaveURL(/\/entrar/)
    for (const [path, ready] of [
      ['/', 'Obras mais lidas'],
      ['/estatisticas', 'Obras mais lidas'],
      ['/obras', 'Obras'],
      ['/obras/0193f000-0000-7000-8000-000000000502', 'Jardim de Neon'],
      ['/taxonomias', 'Gêneros, categorias e tags'],
      ['/usuarios', 'Usuários'],
      ['/cargos', 'Cargos e permissões'],
      ['/auditoria', 'Auditoria'],
    ] as const) {
      await page.goto(`${ADMIN_URL}${path}`)
      await expect(page.getByRole('heading', { name: ready }).first()).toBeVisible()
      await page.waitForLoadState('networkidle')
      await expectAccessible(page, `admin ${path}`)
    }
    await page.setViewportSize(MOBILE)
    await page.goto(`${ADMIN_URL}/obras`)
    await page.waitForLoadState('networkidle')
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)
    expect(overflow, 'admin page body must not scroll sideways (tables scroll inside their wrapper)').toBeLessThanOrEqual(1)
  })

  // WCAG 1.4.4 / 1.4.10: a 1280 px window at 200% zoom is a 640 CSS px
  // viewport with twice the pixel density; at 400% it is 320 px.
  test('zoom: 200% and 400% reflow without sideways scrolling', async ({ browser }) => {
    for (const width of [640, 320]) {
      const context = await browser.newContext({ viewport: { width, height: 400 }, deviceScaleFactor: 1280 / width })
      const page = await context.newPage()
      for (const [path, ready] of [
        ['/', 'Novos capítulos'],
        ['/catalogo', 'Catálogo'],
        ['/obras/jardim-de-neon', 'Jardim de Neon'],
        ['/entrar', 'Entrar'],
      ] as const) {
        await page.goto(`${READER_URL}${path}`)
        await expect(page.getByRole('heading', { name: ready }).first()).toBeVisible()
        await page.waitForLoadState('networkidle')
        const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)
        expect(overflow, `${path} at ${width} px`).toBeLessThanOrEqual(1)
        // nothing of the header is pushed off screen
        await expect(page.getByRole('banner').getByRole('link', { name: /Mangytoons/ }).first()).toBeInViewport()
      }
      await context.close()
    }
  })
})
