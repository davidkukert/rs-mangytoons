import { expect, test, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL } from '../env'
import { expectAccessible, trackErrors } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required for admin tests')

async function signIn(page: Page) {
  await page.goto(`${ADMIN_URL}/entrar`)
  await page.getByLabel('E-mail ou usuário').fill(ADMIN_LOGIN)
  await page.getByLabel('Senha').fill(ADMIN_PASSWORD)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Painel' })).toBeVisible()
}

test.describe('admin shell', () => {
  test('sidebar, breadcrumbs, quick search, theme and account menu', async ({ page }) => {
    const errors = trackErrors(page)
    await signIn(page)

    // grouped sidebar, the current section marked
    const nav = page.getByRole('navigation', { name: 'Seções do painel' })
    await expect(nav.getByText('Conteúdo', { exact: true })).toBeVisible()
    await expect(nav.getByRole('link', { name: 'Painel' })).toHaveAttribute('aria-current', 'page')

    // the account button shows the readable role
    await expect(page.getByRole('button', { name: /Conta de .*Administrador/ })).toBeVisible()

    // Ctrl+K: search a work and open it with the keyboard
    await page.keyboard.press('Control+k')
    const search = page.getByRole('combobox', { name: 'Pesquisar páginas, obras e usuários' })
    await expect(search).toBeFocused()
    await search.fill('Jardim')
    await expect(page.getByRole('option', { name: /Jardim de Neon/ })).toBeVisible()
    await expectAccessible(page, 'admin quick search')
    await search.press('Enter')
    await expect(page.getByRole('heading', { level: 1, name: 'Jardim de Neon' })).toBeVisible()

    // breadcrumbs: section link + current page
    const trail = page.getByRole('navigation', { name: 'Trilha' })
    await expect(trail.getByText('Jardim de Neon')).toHaveAttribute('aria-current', 'page')
    await trail.getByRole('link', { name: 'Obras' }).click()
    await expect(page.getByRole('heading', { level: 1, name: 'Obras' })).toBeVisible()

    // pages are searchable too (accents ignored)
    await page.getByRole('button', { name: 'Pesquisar' }).click()
    await page.getByRole('combobox').fill('auditoria')
    await page.getByRole('option', { name: 'Auditoria' }).click()
    await expect(page.getByRole('heading', { level: 1, name: 'Auditoria' })).toBeVisible()

    // theme: dark, kept after reload
    await page.getByRole('button', { name: 'Tema' }).click()
    await page.getByRole('menuitemcheckbox', { name: 'Escuro' }).click()
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
    await page.reload()
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')

    // collapsed sidebar: icons with names, kept after reload
    await page.getByRole('button', { name: 'Recolher menu lateral' }).click()
    await expect(nav.getByRole('link', { name: 'Obras' })).toBeVisible()
    await page.reload()
    await expect(page.getByRole('button', { name: 'Expandir menu lateral' })).toHaveAttribute('aria-pressed', 'true')
    await expectAccessible(page, 'admin collapsed sidebar (dark)')
    await page.getByRole('button', { name: 'Expandir menu lateral' }).click()

    await page.getByRole('button', { name: 'Tema' }).click()
    await page.getByRole('menuitemcheckbox', { name: 'Sistema' }).click()
    await expect(page.locator('html')).not.toHaveAttribute('data-theme', /.*/)

    // phone: the sidebar becomes a drawer
    await page.setViewportSize({ width: 390, height: 844 })
    await page.getByRole('button', { name: 'Abrir menu' }).click()
    const drawer = page.getByRole('dialog', { name: 'Menu' })
    await drawer.getByRole('link', { name: 'Usuários' }).click()
    await expect(page.getByRole('heading', { level: 1, name: 'Usuários' })).toBeVisible()
    await expect(drawer).toBeHidden()

    // the account menu signs out
    await page.getByRole('button', { name: /Conta de/ }).click()
    await page.getByRole('menuitem', { name: 'Sair' }).click()
    await expect(page).toHaveURL(/\/entrar/)
    expect(errors).toEqual([])
  })

  test('every screen fits a 320 px phone, with tables as cards', async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 640 })
    await signIn(page)
    const fits = async (path: string) => {
      await page.goto(`${ADMIN_URL}${path}`)
      await expect(page.getByRole('heading', { level: 1 }).first()).toBeVisible()
      await page.waitForLoadState('networkidle')
      expect(await page.evaluate(() => document.documentElement.scrollWidth), path).toBeLessThanOrEqual(320)
      // nothing is cut at the right edge either
      const cut = await page.locator('main :is(td, .btn, .input, .badge):visible').evaluateAll(els =>
        els.filter(e => !e.closest('.sr-only') && e.getBoundingClientRect().right > innerWidth + 0.5).map(e => e.textContent!.trim() || e.className))
      expect(cut, path).toEqual([])
    }
    for (const path of ['/', '/obras/nova', '/criadores', '/taxonomias', '/usuarios', '/cargos', '/auditoria', '/obras']) await fits(path)

    // still a table for assistive technology, with the labels beside the values
    const row = page.getByRole('table').getByRole('row').nth(1)
    await expect(row.getByRole('cell').nth(3)).toHaveAttribute('data-label', 'Tipo')
    await expectAccessible(page, 'admin works as cards')

    await fits((await row.getByRole('link').first().getAttribute('href'))!)
    await page.goto(`${ADMIN_URL}/usuarios`)
    await fits((await page.getByRole('table').getByRole('link').first().getAttribute('href'))!)
  })

  test('dashboard: period, chart, links and empty state', async ({ page }) => {
    const errors = trackErrors(page)
    await signIn(page)

    const chart = page.getByRole('img', { name: /leitores por dia|Sem leitores/ })
    await expect(chart).toBeVisible()
    await page.getByRole('radio', { name: '30 dias' }).click()
    await expect(page.getByRole('radio', { name: '30 dias' })).toHaveAttribute('aria-checked', 'true')
    await expect(page.getByText('vs. 30 dias anteriores').first()).toBeVisible()

    // keyboard: arrows inside the chart show a day's value
    await chart.focus()
    await page.keyboard.press('End')
    await expect(page.locator('.tip')).toContainText('leitores')

    // the table view has every day of the period
    await page.getByText('Ver tabela').click()
    await expect(page.locator('details tbody tr')).toHaveCount(30)

    // the trash card opens the works list on the trash tab
    await page.getByRole('link', { name: 'Abrir a lixeira (Na lixeira)' }).click()
    await expect(page.getByRole('tab', { name: 'Lixeira' })).toHaveAttribute('aria-selected', 'true')
    await expect(page).toHaveURL(/aba=lixeira/)

    // a quiet install: no readers, no works yet
    await page.route('**/graphql', async (route) => {
      const body = route.request().postDataJSON() as { query?: string, variables?: { days?: number } }
      if (!body?.query?.includes('adminDashboard')) return route.fallback()
      const response = await route.fetch()
      const json = await response.json()
      const dash = json.data.adminDashboard
      dash.activity = dash.activity.map((a: Record<string, unknown>) => ({ ...a, activeReaders: 0, newUsers: 0, chaptersPublished: 0 }))
      dash.topWorks = []
      await route.fulfill({ response, json })
    })
    await page.goto(`${ADMIN_URL}/`)
    await expect(page.getByText('Sem leitores no período')).toBeVisible()
    await expect(page.getByText('Nenhuma obra ainda', { exact: true })).toBeVisible()
    await expect(page.getByText('estável').first()).toBeVisible()
    await expectAccessible(page, 'admin dashboard empty')
    expect(errors).toEqual([])
  })

  test('tables: sort by header, density and selection', async ({ page }) => {
    const errors = trackErrors(page)
    await signIn(page)
    await page.goto(`${ADMIN_URL}/obras`)
    const table = page.getByRole('table', { name: 'Obras' })
    await expect(table.getByRole('row').nth(1)).toBeVisible()

    // the header sorts (the "Ordem" select follows)
    const title = table.getByRole('columnheader', { name: 'Título' })
    await expect(title).toHaveAttribute('aria-sort', 'none')
    await title.getByRole('button').click()
    await expect(title).toHaveAttribute('aria-sort', 'ascending')
    await expect(page.getByLabel('Ordem')).toHaveValue('TITLE_ASC')
    const titles = await table.locator('tbody tr td:nth-child(3) a').allTextContents()
    expect(titles.map(t => t.trim())).toEqual([...titles.map(t => t.trim())].sort((a, b) => a.localeCompare(b, 'pt-BR')))

    // density: compact rows, shared by the other tables and kept
    const density = page.getByRole('button', { name: 'Compacta' })
    const before = await table.locator('tbody tr').first().boundingBox()
    await density.click()
    await expect(density).toHaveAttribute('aria-pressed', 'true')
    const after = await table.locator('tbody tr').first().boundingBox()
    expect(after!.height).toBeLessThan(before!.height)
    await page.goto(`${ADMIN_URL}/usuarios`)
    await expect(page.getByRole('button', { name: 'Compacta' })).toHaveAttribute('aria-pressed', 'true')
    await page.getByRole('button', { name: 'Compacta' }).click()

    // select all → bulk actions; clearing hides them
    await page.goto(`${ADMIN_URL}/obras`)
    await page.getByLabel('Selecionar todas').check()
    const bulk = page.getByRole('region', { name: 'Ações em massa' })
    await expect(bulk).toContainText('selecionada(s)')
    await expectAccessible(page, 'admin works with selection')
    await bulk.getByRole('button', { name: 'Limpar seleção' }).click()
    await expect(bulk).toBeHidden()
    expect(errors).toEqual([])
  })
})
