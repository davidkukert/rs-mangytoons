import { expect, test, type Page } from '@playwright/test'
import { READER_URL } from '../env'
import { expectAccessible } from '../helpers'

const DESKTOP = { width: 1366, height: 768 }
const MOBILE = { width: 390, height: 844 }

/** Opens chapter 1 of a work through its page (fresh settings per test). */
async function openFirstChapter(page: Page, slug: string, settings?: Record<string, unknown>) {
  if (settings) await page.addInitScript(s => localStorage.setItem('mt.reader', s), JSON.stringify(settings))
  await page.goto(`${READER_URL}/obras/${slug}`)
  const href = await page.getByRole('link', { name: 'Começar a ler' }).getAttribute('href')
  await page.goto(`${READER_URL}${href}`)
  await expect(page.getByAltText(/^Página \d+ de 6$/).first()).toBeVisible()
}

/** Every page image on screen fits inside the viewport. */
async function expectWholePagesVisible(page: Page, viewport: { width: number, height: number }) {
  const boxes = await page.locator('.stage img').evaluateAll(els => els.map(e => e.getBoundingClientRect().toJSON() as DOMRect))
  expect(boxes.length).toBeGreaterThan(0)
  for (const b of boxes) {
    expect(b.top).toBeGreaterThanOrEqual(-0.5)
    expect(b.left).toBeGreaterThanOrEqual(-0.5)
    expect(b.bottom).toBeLessThanOrEqual(viewport.height + 0.5)
    expect(b.right).toBeLessThanOrEqual(viewport.width + 0.5)
  }
}

test.describe('chapter viewer', () => {
  test('immersive interface: dark by default, hint, auto-hide and keyboard access', async ({ page }) => {
    await page.setViewportSize(DESKTOP)
    // the site in the light theme: the viewer still reads on dark
    await page.addInitScript(() => localStorage.setItem('mt.theme', 'light'))
    await page.clock.install()
    await openFirstChapter(page, 'a-lamina-do-crepusculo')
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')

    // first use of a paginated mode explains the tap zones; any key dismisses it
    await expect(page.locator('.hint-zones')).toBeVisible()
    await expectAccessible(page, 'viewer (paged, hint)')
    await page.keyboard.press('ArrowLeft') // right-to-left: left = next
    await expect(page.locator('.hint-zones')).toHaveCount(0)
    await expect(page.locator('.count')).toHaveText('2 / 6')

    // the bars hide after a few idle seconds, without leaving the tab order
    await page.clock.runFor(3500)
    await expect(page.locator('.reader')).toHaveClass(/chrome-hidden/)
    await page.keyboard.press('Tab')
    await expect(page.getByRole('link', { name: 'Voltar para a obra' })).toBeFocused()
    await expect(page.locator('.reader')).not.toHaveClass(/chrome-hidden/)

    // "M" toggles them; the site theme comes back when leaving the viewer
    await page.locator('body').click({ position: { x: 5, y: 400 } })
    await page.keyboard.press('m')
    await expect(page.locator('.reader')).toHaveClass(/chrome-hidden/)
    await page.keyboard.press('m')
    await expect(page.locator('.reader')).not.toHaveClass(/chrome-hidden/)
    await page.getByRole('link', { name: 'Voltar para a obra' }).click()
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
  })

  test('shortcuts help, double pages and the whole page in view', async ({ page }) => {
    await page.setViewportSize(DESKTOP)
    await openFirstChapter(page, 'a-lamina-do-crepusculo', { fit: 'height' })
    await page.keyboard.press('?')
    const help = page.getByRole('dialog', { name: 'Atalhos de teclado' })
    await expect(help).toContainText('Tela cheia')
    await expectAccessible(page, 'viewer shortcuts')
    await page.keyboard.press('Escape')
    await expect(help).toHaveCount(0)

    // "Página inteira": the page fits 1366×768
    await expectWholePagesVisible(page, DESKTOP)

    // double pages: the cover alone, then pairs (right-to-left order)
    await page.keyboard.press('s')
    const settings = page.getByRole('dialog', { name: 'Ajustes de leitura' })
    await settings.getByLabel('Página dupla').check()
    await expectAccessible(page, 'viewer settings')
    await page.keyboard.press('Escape')
    await expect(page.locator('.count')).toHaveText('1 / 6')
    await page.keyboard.press('ArrowLeft')
    await expect(page.locator('.count')).toHaveText('2–3 / 6')
    const two = await page.getByAltText('Página 2 de 6').boundingBox()
    const three = await page.getByAltText('Página 3 de 6').boundingBox()
    expect(two!.x).toBeGreaterThan(three!.x) // page 2 on the right
    await expectWholePagesVisible(page, DESKTOP)
  })

  test('the whole page fits a phone screen and double pages fall back to single', async ({ page }) => {
    await page.setViewportSize(MOBILE)
    await openFirstChapter(page, 'jardim-de-neon', { mode: 'double', fit: 'height' })
    await expect(page.locator('.mode-paged')).toBeVisible()
    await expectWholePagesVisible(page, MOBILE)
    await page.keyboard.press('s')
    await expect(page.getByRole('dialog', { name: 'Ajustes de leitura' }).getByLabel('Página dupla')).toBeDisabled()
  })

  for (const [device, viewport] of Object.entries({ desktop: DESKTOP, phone: MOBILE })) {
    test(`pages open clear of the bars and fit the screen (${device})`, async ({ page }) => {
      await page.setViewportSize(viewport)
      for (const mode of ['vertical', 'horizontal', 'paged']) {
        for (const fit of ['screen', 'width', 'height']) {
          await openFirstChapter(page, 'jardim-de-neon', { mode, fit, maxWidth: 480 })
          const label = `${mode}/${fit}`
          const bar = (await page.locator('.topbar').boundingBox())!
          const img = (await page.getByAltText('Página 1 de 6').boundingBox())!
          expect(img.y, label).toBeGreaterThanOrEqual(bar.y + bar.height - 0.5)
          expect(img.x, label).toBeGreaterThanOrEqual(-0.5)
          expect(img.x + img.width, label).toBeLessThanOrEqual(viewport.width + 0.5)
          if (mode !== 'vertical' && fit !== 'width') {
            const foot = (await page.locator('.bottombar').boundingBox())!
            expect(img.y + img.height, label).toBeLessThanOrEqual(foot.y + 0.5)
          }
          if (mode === 'vertical') expect(img.width, label).toBeLessThanOrEqual(480.5)
          expect(await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth), label).toBe(0)
        }
      }
    })
  }

  test('a very narrow phone shows the whole title and reachable settings', async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 640 })
    await openFirstChapter(page, 'jardim-de-neon', { mode: 'paged' })
    const title = page.locator('.topbar strong')
    await expect(title).toHaveText('Jardim de Neon')
    expect(await title.evaluate(e => e.scrollWidth <= e.clientWidth)).toBe(true)
    await page.getByRole('button', { name: 'Ajustes' }).click()
    await expect(page.getByRole('dialog', { name: 'Ajustes de leitura' })).toBeVisible()
  })

  test('the column width setting resizes the pages and scrolling hides the bars', async ({ page }) => {
    await page.setViewportSize(DESKTOP)
    await openFirstChapter(page, 'jardim-de-neon', { mode: 'vertical' })
    const width = async () => Math.round((await page.getByAltText('Página 1 de 6').boundingBox())!.width)
    expect(await width()).toBe(800)
    await page.keyboard.press('s')
    await page.getByLabel(/Largura máxima da coluna/).fill('1200')
    await expect.poll(width).toBe(1200)
    await page.getByLabel(/Largura máxima da coluna/).fill('480')
    await expect.poll(width).toBe(480)
    await page.keyboard.press('Escape')
    await page.mouse.move(600, 400)
    await page.mouse.wheel(0, 400)
    await expect(page.locator('.reader')).toHaveClass(/chrome-hidden/)
  })

  test('a wide page is reachable from top to bottom and the next one opens at its top', async ({ page }) => {
    await page.setViewportSize(DESKTOP)
    await openFirstChapter(page, 'jardim-de-neon', { mode: 'paged', fit: 'width' })
    await page.evaluate(() => window.scrollTo(0, 900))
    await page.keyboard.press('ArrowRight')
    await expect(page.locator('.count')).toHaveText('2 / 6')
    await expect.poll(() => page.evaluate(() => window.scrollY)).toBe(0)

    await openFirstChapter(page, 'jardim-de-neon', { mode: 'horizontal', fit: 'width' })
    const first = page.locator('[data-page="1"]')
    await first.evaluate(el => el.scrollTo(0, el.scrollHeight))
    const img = (await page.getByAltText('Página 1 de 6').boundingBox())!
    const foot = (await page.locator('.bottombar').boundingBox())!
    expect(img.y + img.height).toBeLessThanOrEqual(foot.y + 0.5)
  })

  test('end of chapter: next chapter card and automatic advance', async ({ page }) => {
    await page.setViewportSize(DESKTOP)
    await page.clock.install()
    await openFirstChapter(page, 'a-lamina-do-crepusculo', { mode: 'paged' })
    await page.keyboard.press('End')
    await expect(page.locator('.count')).toHaveText('6 / 6')
    await page.keyboard.press('ArrowLeft')
    const end = page.getByRole('region', { name: 'Fim de Capítulo 1' })
    await expect(end).toContainText('Próximo capítulo')
    await expect(end.getByRole('link', { name: 'Voltar para a obra' })).toBeVisible()
    await expectAccessible(page, 'viewer end card')
    await end.getByRole('button', { name: 'Próximo: Capítulo 2' }).click()
    await expect(page.getByText('Capítulo 2', { exact: true }).first()).toBeVisible()
    await expect(page.locator('.count')).toHaveText('1 / 6')

    // with automatic advance: a cancellable countdown, then the next chapter
    await page.keyboard.press('s')
    await page.getByRole('dialog', { name: 'Ajustes de leitura' }).getByLabel('Abrir o próximo capítulo ao terminar').check()
    await page.keyboard.press('Escape')
    await page.keyboard.press('End')
    await expect(page.locator('.count')).toHaveText('6 / 6')
    await page.keyboard.press('ArrowLeft')
    await expect(page.getByRole('status').filter({ hasText: /Abrindo em \d s/ })).toBeVisible()
    await page.clock.runFor(5500)
    await expect(page.getByText('Capítulo 3', { exact: true }).first()).toBeVisible()
  })

  test('a page that fails to load can be retried on its own', async ({ page }) => {
    await page.setViewportSize(DESKTOP)
    // chapter images fail until the reader asks to retry
    let online = false
    await page.route(/\/chapters\//, route => (online ? route.continue() : route.abort()))
    await openFirstChapter(page, 'jardim-de-neon', { mode: 'vertical' }).catch(() => undefined)
    const first = page.locator('[data-page="1"]')
    await expect(first.getByRole('alert')).toContainText('A página 1 não carregou.')
    await expectAccessible(page, 'viewer with a failed page')
    online = true
    await first.getByRole('button', { name: 'Tentar novamente' }).click()
    await expect(page.getByAltText('Página 1 de 6')).toBeVisible()
    await expect(first.getByRole('alert')).toHaveCount(0)
  })

  test('lighter pages: the copy that fits the screen, saving data and zoom', async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 640 })
    // the seeded pages are too small to have copies
    await page.route('**/graphql', async (route) => {
      if (!route.request().postData()?.includes('query ReaderChapter')) return route.continue()
      const res = await route.fetch()
      const body = await res.json()
      for (const p of body.data.chapter.pages) {
        p.image.width = 1600
        p.image.height = 2400
        p.image.variants = [720, 1080].map(width => ({ width, url: `${p.image.url}&copy=${width}` }))
      }
      await route.fulfill({ response: res, json: body })
    })
    let broken = false
    await page.route(/copy=/, route => (broken ? route.abort() : route.continue({ url: route.request().url().replace(/&copy=\d+/, '') })))
    await openFirstChapter(page, 'jardim-de-neon', { mode: 'vertical', maxWidth: 1400 })
    const first = page.getByAltText('Página 1 de 6')
    await expect(first).toHaveAttribute('src', /copy=720/)

    // a wide screen needs more, unless saving data
    await page.setViewportSize({ width: 1000, height: 640 })
    await expect(first).toHaveAttribute('src', /copy=1080/)
    await page.keyboard.press('s')
    const panel = page.getByRole('dialog', { name: 'Ajustes de leitura' })
    await panel.getByLabel('Economizar dados').check()
    await expect(first).toHaveAttribute('src', /copy=720/)
    await expectAccessible(page, 'reading settings, saving data')
    await panel.getByRole('button', { name: 'Aumentar zoom' }).click()
    await expect(first).not.toHaveAttribute('src', /copy=/)

    broken = true
    await panel.getByRole('button', { name: '100%' }).click()
    await page.setViewportSize({ width: 320, height: 640 })
    await expect(first).not.toHaveAttribute('src', /copy=/)
    await expect(page.locator('[data-page="1"]').getByRole('alert')).toHaveCount(0)
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320)
  })
})
