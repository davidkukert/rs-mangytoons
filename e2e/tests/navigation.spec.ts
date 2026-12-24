import { expect, test } from '@playwright/test'
import { READER_URL } from '../env'
import { expectAccessible } from '../helpers'

const MOBILE = { width: 390, height: 844 }

test.describe('reader navigation (header, search, theme, bottom bar)', () => {
  test('new visitors start in the dark theme and the choice persists', async ({ page }) => {
    await page.goto(READER_URL)
    await expect(page.getByRole('heading', { name: 'Novos capítulos' })).toBeVisible()
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')

    // keyboard only: open the theme menu and pick "Claro"
    await page.getByRole('button', { name: 'Tema' }).focus()
    await page.keyboard.press('Enter')
    await expect(page.getByRole('menu')).toBeVisible()
    await page.getByRole('menuitemcheckbox', { name: 'Claro' }).focus()
    await page.keyboard.press('Enter')
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
    await expect(page.getByRole('menu')).toHaveCount(0)

    await page.reload()
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')

    // "Sistema" removes the attribute: the tokens follow the OS
    await page.getByRole('button', { name: 'Tema' }).click()
    await page.getByRole('menuitemcheckbox', { name: 'Sistema' }).click()
    await expect(page.locator('html')).not.toHaveAttribute('data-theme', /.+/)
  })

  test('header search: suggestions by keyboard and full catalog search', async ({ page }) => {
    await page.goto(READER_URL)
    const search = page.getByRole('combobox', { name: 'Buscar obras' })
    await search.fill('jard')
    await expect(page.getByRole('option', { name: /Jardim de Neon/ })).toBeVisible()
    await expect(search).toHaveAttribute('aria-expanded', 'true')
    await expectAccessible(page, 'header search suggestions')

    await page.keyboard.press('ArrowDown')
    await expect(search).toHaveAttribute('aria-activedescendant', /opcao-0/)
    await page.keyboard.press('Enter')
    await expect(page).toHaveURL(/\/obras\/jardim-de-neon$/)
    await expect(page.getByRole('heading', { level: 1, name: 'Jardim de Neon' })).toBeVisible()

    // Enter without a highlighted suggestion searches the catalog
    await search.fill('drag')
    await page.keyboard.press('Enter')
    await expect(page).toHaveURL(/\/catalogo\?q=drag$/)
  })

  test('main navigation, footer pages and skip link', async ({ page }) => {
    await page.goto(READER_URL)
    const nav = page.getByRole('navigation', { name: 'Principal' })
    await nav.getByRole('link', { name: 'Catálogo' }).click()
    await expect(page.getByRole('heading', { level: 1, name: 'Catálogo' })).toBeVisible()
    await expect(nav.getByRole('link', { name: 'Catálogo' })).toHaveAttribute('aria-current', 'page')

    await page.getByRole('contentinfo').getByRole('link', { name: 'Sobre' }).click()
    await expect(page.getByRole('heading', { level: 1, name: 'Sobre' })).toBeVisible()
    await expectAccessible(page, 'about page')
    await page.getByRole('contentinfo').getByRole('link', { name: 'Termos de uso' }).click()
    await expect(page.getByRole('heading', { level: 1, name: 'Termos de uso' })).toBeVisible()
    await expectAccessible(page, 'terms page')

    // the first Tab stop skips to the content
    await page.reload()
    await expect(page.getByRole('heading', { level: 1, name: 'Termos de uso' })).toBeVisible()
    await page.keyboard.press('Tab')
    await expect(page.getByRole('link', { name: 'Pular para o conteúdo' })).toBeFocused()
    await page.keyboard.press('Enter')
    await expect(page.locator('#conteudo')).toBeFocused()
  })

  test('covers: resized copies, priority for the main one, page announced', async ({ page }) => {
    await page.goto(READER_URL)
    await expect(page.getByRole('heading', { name: 'Novos capítulos' })).toBeVisible()
    // cards: lazy, with the copies the API made on upload (a seeded 360 px
    // cover; works created by other tests may be narrower)
    const card = page.locator('.work-card:has(a[href$="/obras/jardim-de-neon"]) .cover img').first()
    await expect(card).toHaveAttribute('loading', 'lazy')
    await expect(card).toHaveAttribute('srcset', /-w160\.jpg[^,]* 160w, .*-w320\.jpg[^,]* 320w/)
    await expect(card).toHaveAttribute('sizes', /45vw/)

    await page.goto(`${READER_URL}/obras/jardim-de-neon`)
    const cover = page.getByRole('img', { name: 'Capa de Jardim de Neon' })
    await expect(cover).toHaveAttribute('fetchpriority', 'high')
    await expect(cover).toHaveAttribute('loading', 'eager')
    await expect(cover).toHaveAttribute('srcset', / 160w, /)
    // the blurred backdrop only needs the smallest copy
    await expect(page.locator('.banner .backdrop img')).toHaveAttribute('src', /-w160\.jpg/)

    // client-side navigation is announced with the new page title
    await page.getByRole('navigation', { name: 'Principal' }).getByRole('link', { name: 'Catálogo' }).click()
    await expect(page.locator('.nuxt-route-announcer')).toContainText('Catálogo')
  })

  test('mobile: compact header, bottom navigation and search dialog', async ({ page }) => {
    await page.setViewportSize(MOBILE)
    await page.goto(READER_URL)
    await expect(page.getByRole('heading', { name: 'Novos capítulos' })).toBeVisible()

    const header = await page.locator('header').first().boundingBox()
    expect(header!.height).toBeLessThanOrEqual(56)

    const bottom = page.getByRole('navigation', { name: 'Principal' })
    await expect(bottom.getByRole('link')).toHaveCount(5)
    const box = await bottom.boundingBox()
    expect(box!.y + box!.height).toBeCloseTo(MOBILE.height, 0)
    await expect(bottom.getByRole('link', { name: 'Início' })).toHaveAttribute('aria-current', 'page')

    await bottom.getByRole('link', { name: 'Catálogo' }).click()
    await expect(page.getByRole('heading', { level: 1, name: 'Catálogo' })).toBeVisible()
    await expect(bottom.getByRole('link', { name: 'Catálogo' })).toHaveAttribute('aria-current', 'page')

    // the last content is not hidden behind the fixed bar (after the results load)
    await expect(page.getByText(/obras? encontradas?/)).toBeVisible()
    const notice = page.getByText(/Sua próxima história começa aqui/)
    await expect.poll(async () => {
      await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight))
      const text = await notice.boundingBox()
      const bar = await bottom.boundingBox()
      return bar!.y - (text!.y + text!.height)
    }, { message: 'footer notice above the bottom bar' }).toBeGreaterThanOrEqual(0)

    await page.getByRole('button', { name: 'Buscar obras' }).click()
    const dialog = page.getByRole('dialog', { name: 'Buscar' })
    await expect(dialog).toBeVisible()
    await expect(dialog.getByRole('combobox')).toBeFocused()
    await page.keyboard.type('jard')
    await expect(dialog.getByRole('option', { name: /Jardim de Neon/ })).toBeVisible()
    await expectAccessible(page, 'mobile search dialog')
    // Esc: closes the suggestions, clears the text, then closes the dialog
    await page.keyboard.press('Escape')
    await expect(dialog.getByRole('option')).toHaveCount(0)
    await page.keyboard.press('Escape')
    await expect(dialog.getByRole('combobox')).toHaveValue('')
    await page.keyboard.press('Escape')
    await expect(dialog).toHaveCount(0)
    await page.getByRole('button', { name: 'Buscar obras' }).click()
    await page.keyboard.type('jard')
    await dialog.getByRole('option', { name: /Jardim de Neon/ }).click()
    await expect(page).toHaveURL(/\/obras\/jardim-de-neon$/)
    await expect(dialog).toHaveCount(0)
  })
})
