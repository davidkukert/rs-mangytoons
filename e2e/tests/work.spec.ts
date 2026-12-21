import { expect, test } from '@playwright/test'
import { READER_URL } from '../env'
import { expectAccessible } from '../helpers'

const MOBILE = { width: 390, height: 844 }

test.describe('work page', () => {
  test('header: badges, alternative title, credits and actions for visitors', async ({ page }) => {
    await page.goto(`${READER_URL}/obras/jardim-de-neon`)
    await expect(page.getByRole('heading', { level: 1, name: 'Jardim de Neon' })).toBeVisible()
    const details = page.getByRole('list', { name: 'Detalhes' })
    await expect(details).toContainText('Manhwa')
    await expect(details).toContainText('Em andamento')
    await expect(details).toContainText('Leitura: Rolagem vertical')
    await expect(page.getByText('Neon Garden')).toBeVisible()
    await expect(page.getByRole('link', { name: 'Começar a ler' })).toBeVisible()
    await expect(page.getByRole('link', { name: 'Entre para salvar' })).toBeVisible()
    // metrics are only shown when there is something to show
    await expect(page.getByText(/(^|· )0 favoritos?/)).toHaveCount(0)
    await expectAccessible(page, 'work page')

    // the author link opens the catalog filtered by that creator
    const author = page.getByRole('link', { name: 'Helena Moura' })
    await author.click()
    await expect(page).toHaveURL(/\/catalogo\?autor=/)
    await expect(page.getByRole('button', { name: 'Remover filtro Por Helena Moura' })).toBeVisible()
    await expect(page.getByRole('link', { name: 'Jardim de Neon' })).toBeVisible()
  })

  test('tags lead to the catalog and similar works are suggested', async ({ page }) => {
    // its first genre (Ação) has no other works: the next one (Fantasia) does
    await page.goto(`${READER_URL}/obras/a-lamina-do-crepusculo`)
    const similar = page.getByRole('region', { name: 'Obras parecidas' })
    await expect(similar.getByRole('link', { name: 'O Último Dragão de Jade' })).toBeVisible()
    await expect(similar.getByRole('link', { name: 'A Lâmina do Crepúsculo' })).toHaveCount(0)

    await page.goto(`${READER_URL}/obras/jardim-de-neon`)

    const tag = page.getByRole('list', { name: 'Gêneros e tags' }).getByRole('link', { name: /^#/ }).first()
    const name = (await tag.textContent())!.trim()
    await tag.click()
    await expect(page).toHaveURL(/\/catalogo\?tag=/)
    await expect(page.getByRole('button', { name: `Remover filtro ${name}` })).toBeVisible()
    await expect(page.getByRole('link', { name: 'Jardim de Neon' })).toBeVisible()
  })

  test('chapter list: order, jump to a chapter and empty search', async ({ page }) => {
    await page.goto(`${READER_URL}/obras/jardim-de-neon`)
    const list = page.getByRole('region', { name: /Capítulos/ })
    const links = list.getByRole('listitem').getByRole('link')
    await expect(links.first()).toContainText('Capítulo 3') // newest first
    await list.getByRole('button', { name: 'Mais recentes primeiro' }).click()
    await expect(links.first()).toContainText('Capítulo 1')
    // the full date is available on the relative one
    await expect(list.locator('time').first()).toHaveAttribute('title', /\d{4}/)

    const find = list.getByLabel('Ir para o capítulo')
    await find.fill('2')
    await expect(links).toHaveCount(1)
    await expect(links.first()).toContainText('Capítulo 2')
    await find.fill('nada-disso')
    await expect(list.getByText('Nenhum capítulo corresponde a “nada-disso”')).toBeVisible()
    await list.getByRole('button', { name: 'Mostrar todos' }).click()
    await expect(links).toHaveCount(3)
  })

  test('share copies the link', async ({ page, context }) => {
    await context.grantPermissions(['clipboard-read', 'clipboard-write'])
    await page.goto(`${READER_URL}/obras/jardim-de-neon`)
    await page.getByRole('button', { name: 'Compartilhar' }).click()
    await expect(page.getByText('Link copiado').first()).toBeVisible()
    expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(`${READER_URL}/obras/jardim-de-neon`)
  })

  test('mobile layout and a missing work', async ({ page }) => {
    await page.setViewportSize(MOBILE)
    await page.goto(`${READER_URL}/obras/o-ultimo-dragao-de-jade`)
    await expect(page.getByRole('heading', { level: 1, name: 'O Último Dragão de Jade' })).toBeVisible()
    const header = await page.locator('header.banner').boundingBox()
    expect(header!.width).toBeCloseTo(MOBILE.width, 0) // full width on phones
    await expectAccessible(page, 'work page (mobile)')

    await page.goto(`${READER_URL}/obras/nao-existe`)
    await expect(page.getByRole('heading', { name: 'Obra não encontrada' })).toBeAttached()
    await expect(page.getByRole('link', { name: 'Ir para o catálogo' })).toBeVisible()
  })
})
