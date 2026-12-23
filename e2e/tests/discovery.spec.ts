import { expect, test, type Page } from '@playwright/test'
import { READER_URL } from '../env'
import { expectAccessible } from '../helpers'

const MOBILE = { width: 390, height: 844 }

/** Sum of layout shifts (CLS) observed until the page settles. */
async function layoutShift(page: Page, url: string, ready: () => Promise<void>): Promise<number> {
  await page.addInitScript(() => {
    const w = window as unknown as { __cls: number }
    w.__cls = 0
    new PerformanceObserver((list) => {
      for (const e of list.getEntries() as (PerformanceEntry & { value: number, hadRecentInput: boolean })[]) {
        if (!e.hadRecentInput) w.__cls += e.value
      }
    }).observe({ type: 'layout-shift', buffered: true })
  })
  await page.goto(url)
  await ready()
  await page.waitForLoadState('networkidle')
  await page.waitForTimeout(500)
  return page.evaluate(() => (window as unknown as { __cls: number }).__cls)
}

test.describe('discovery (home, cards, catalog)', () => {
  test('featured carousel: controls, autoplay and pausing', async ({ page }) => {
    await page.clock.install()
    await page.goto(READER_URL)
    const hero = page.getByRole('region', { name: 'Em destaque' })
    await expect(hero).toBeVisible()
    const slide = hero.locator('[aria-roledescription="destaque"]')
    await expect(slide).toHaveAttribute('aria-label', /^1 de \d+:/)
    await expect(hero.getByRole('link', { name: /^Ler agora: / })).toBeVisible()
    await expectAccessible(page, 'home with carousel')

    // previous/next and the slide buttons
    await hero.getByRole('button', { name: 'Próximo destaque' }).click()
    await expect(slide).toHaveAttribute('aria-label', /^2 de /)
    await hero.getByRole('button', { name: 'Destaque anterior' }).click()
    await expect(slide).toHaveAttribute('aria-label', /^1 de /)
    await hero.getByRole('button', { name: /^Destaque 3:/ }).click()
    await expect(hero.getByRole('button', { name: /^Destaque 3:/ })).toHaveAttribute('aria-current', 'true')

    // focus inside pauses the rotation; leaving it resumes
    await page.clock.runFor(15_000)
    await expect(slide).toHaveAttribute('aria-label', /^3 de /)
    await page.getByRole('link', { name: 'Mangytoons — início' }).focus()
    await page.mouse.move(0, 0)
    await page.clock.runFor(7_500)
    await expect(slide).toHaveAttribute('aria-label', /^4 de /)

    // the pause button stops it for good
    await hero.getByRole('button', { name: 'Pausar destaques' }).click()
    await page.getByRole('link', { name: 'Mangytoons — início' }).focus()
    await page.clock.runFor(30_000)
    await expect(slide).toHaveAttribute('aria-label', /^4 de /)
    await expect(hero.getByRole('button', { name: 'Retomar destaques' })).toBeVisible()
  })

  test('featured carousel does not move with reduced motion', async ({ page }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' })
    await page.clock.install()
    await page.goto(READER_URL)
    const hero = page.getByRole('region', { name: 'Em destaque' })
    await expect(hero).toBeVisible()
    await expect(hero.getByRole('button', { name: 'Pausar destaques' })).toHaveCount(0)
    await page.clock.runFor(30_000)
    await expect(hero.locator('[aria-roledescription="destaque"]')).toHaveAttribute('aria-label', /^1 de /)
  })

  test('rails and cards: badges, genre shortcuts and no layout shift', async ({ page }) => {
    const cls = await layoutShift(page, READER_URL, () => expect(page.getByRole('heading', { name: 'Novos capítulos' })).toBeVisible())
    expect(cls, 'home CLS').toBeLessThan(0.05)

    const latest = page.getByRole('region', { name: 'Novos capítulos' })
    const card = latest.getByRole('listitem').filter({ hasText: 'Jardim de Neon' })
    // one link per card, named by the title (the cover is decorative)
    await expect(card.getByRole('link')).toHaveAccessibleName('Jardim de Neon')
    await expect(card).toContainText('Manhwa')
    await expect(card).toContainText(/Cap\. \d+ · Em andamento/)

    await page.getByRole('region', { name: 'Explorar por gênero' }).getByRole('link', { name: 'Ficção científica' }).click()
    await expect(page).toHaveURL(/\/catalogo\?genero=/)
    await expect(page.getByRole('button', { name: 'Remover filtro Ficção científica' })).toBeVisible()
  })

  test('catalog: sidebar, active filters, sorting, list view and empty state', async ({ page }) => {
    const cls = await layoutShift(page, `${READER_URL}/catalogo`, () => expect(page.getByText(/\d+ obras? encontradas?/)).toBeVisible())
    expect(cls, 'catalog CLS').toBeLessThan(0.05)

    const sidebar = page.getByRole('complementary', { name: 'Filtros' })
    const count = page.getByText(/\d+ obras? encontradas?/)
    const results = page.getByRole('main').getByRole('list').last().getByRole('listitem')
    await expect(sidebar).toBeVisible()
    const all = (await count.textContent())!.trim()
    await sidebar.getByRole('button', { name: 'Manhwa' }).click()
    await expect(sidebar.getByRole('button', { name: 'Manhwa' })).toHaveAttribute('aria-pressed', 'true')
    await expect(page).toHaveURL(/tipo=MANHWA/)
    await expect(count).not.toHaveText(all)
    // other tests may add works: every result must be a manhwa
    for (const item of await results.all()) await expect(item).toContainText('Manhwa')
    await expect(page.getByRole('button', { name: /Ocultar filtros.*1 ativos/ })).toBeVisible()

    // removing the active chip brings everything back
    await page.getByRole('button', { name: 'Remover filtro Manhwa' }).click()
    await expect(count).toHaveText(all)

    await page.getByLabel('Ordenar').selectOption('TITLE_ASC')
    await expect(page).toHaveURL(/ordem=TITLE_ASC/)
    await page.getByRole('button', { name: 'Lista' }).click()
    await expect(page.getByRole('button', { name: 'Lista' })).toHaveAttribute('aria-pressed', 'true')
    await expect(page).toHaveURL(/vista=lista/)
    await expectAccessible(page, 'catalog list view')

    // the sidebar collapses
    await page.getByRole('button', { name: /Ocultar filtros/ }).click()
    await expect(sidebar).toHaveCount(0)
    await page.getByRole('button', { name: /^Filtros/ }).click()
    await expect(sidebar).toBeVisible()

    // nothing found: friendly state with a way out
    await sidebar.getByLabel('Buscar por título').fill('zzz-nada-aqui')
    await expect(page.getByText('Nenhuma obra encontrada')).toBeVisible()
    await page.getByRole('button', { name: 'Limpar filtros' }).click()
    await expect(page.getByText(/\d+ obras? encontradas?/)).toBeVisible()
    await expect(sidebar.getByLabel('Buscar por título')).toHaveValue('')

    // without accents and with a slip
    await sidebar.getByLabel('Buscar por título').fill('lamnia do crepusculo')
    await expect(results.filter({ hasText: 'A Lâmina do Crepúsculo' })).toHaveCount(1)
    await page.getByRole('button', { name: /^Remover filtro “/ }).click()
    await expect(count).toHaveText(all)

    // leaving a genre out, until it is wanted; and a tag
    const without = sidebar.getByRole('combobox', { name: 'Sem estes gêneros' })
    await without.fill('fant')
    await without.press('Enter')
    await without.press('Escape')
    await expect(page).toHaveURL(/sem=/)
    await expect(page.getByRole('button', { name: 'Remover filtro Sem Fantasia' })).toBeVisible()
    await expect(results.filter({ hasText: 'A Lâmina do Crepúsculo' })).toHaveCount(0)
    await expectAccessible(page, 'catalog without a genre')
    await sidebar.getByRole('button', { name: 'Fantasia', exact: true }).click()
    await expect(page).not.toHaveURL(/sem=/)
    await expect(results.filter({ hasText: 'A Lâmina do Crepúsculo' })).toHaveCount(1)
    await page.getByRole('button', { name: 'Remover filtro Fantasia' }).click()
    await sidebar.getByRole('combobox', { name: 'Tags' }).press('ArrowDown')
    await sidebar.getByRole('combobox', { name: 'Tags' }).press('Enter')
    await expect(page).toHaveURL(/tag=/)
    await page.getByRole('button', { name: 'Limpar tudo' }).click()

    // a malformed genre id in an old link is ignored instead of failing
    await page.goto(`${READER_URL}/catalogo?genero=nao-existe`)
    await expect(page.getByText(/\d+ obras? encontradas?/)).toBeVisible()
  })

  test('mobile catalog: filters in a drawer', async ({ page }) => {
    await page.setViewportSize(MOBILE)
    await page.goto(`${READER_URL}/catalogo`)
    await expect(page.getByText(/\d+ obras? encontradas?/)).toBeVisible()
    await expect(page.getByRole('complementary', { name: 'Filtros' })).toHaveCount(0)

    await page.getByRole('button', { name: /^Filtros/ }).click()
    const drawer = page.getByRole('dialog', { name: 'Filtros' })
    await expect(drawer).toBeVisible()
    await drawer.getByRole('button', { name: 'Manhua' }).click()
    const show = drawer.getByRole('button', { name: /^Ver \d+ obras?$/ })
    await expect(page).toHaveURL(/tipo=MANHUA/)
    await expectAccessible(page, 'catalog filter drawer')
    await page.setViewportSize({ width: 320, height: 640 })
    await drawer.getByRole('combobox', { name: 'Sem estes gêneros' }).click()
    await expect(drawer.getByRole('option').first()).toBeVisible()
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320)
    await page.keyboard.press('Escape')
    await expect(drawer).toBeVisible()
    await page.setViewportSize(MOBILE)
    const label = (await show.textContent())!.trim()
    await show.click()
    await expect(drawer).toHaveCount(0)
    await expect(page.getByRole('button', { name: 'Remover filtro Manhua' })).toBeVisible()
    // the drawer button announced the same number of results
    await expect(page.getByText(/\d+ obras? encontradas?/)).toContainText(label.replace(/^Ver /, ''))
  })
})
