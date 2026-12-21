import { expect, test } from '@playwright/test'
import { READER_URL } from '../env'
import { registerReader, trackErrors, uniqueName } from '../helpers'

test.describe('reader', () => {
  test('sign up, discover, read with saved progress and resume on another device', async ({ page, browser }) => {
    const errors = trackErrors(page)
    await page.goto(READER_URL)
    await expect(page.getByRole('heading', { name: 'Novos capítulos' })).toBeVisible()

    const user = uniqueName('e2e')
    await page.goto(`${READER_URL}/cadastro`)
    await page.getByLabel('E-mail').fill(`${user}@example.com`)
    await page.getByLabel('Nome de usuário').fill(user)
    await page.getByLabel('Nome de exibição (opcional)').fill('Leitora E2E')
    await page.getByLabel('Senha', { exact: true }).fill('senha-segura-123')
    await page.getByRole('button', { name: 'Criar conta' }).click()
    await expect(page.getByRole('button', { name: 'Leitora E2E' })).toBeVisible()

    await page.goto(`${READER_URL}/catalogo?q=jardim`)
    await expect(page.getByText('1 obra encontrada')).toBeVisible()
    await page.getByRole('link', { name: /Jardim de Neon/ }).first().click()
    await expect(page.getByRole('heading', { level: 1, name: 'Jardim de Neon' })).toBeVisible()
    await page.getByRole('button', { name: 'Adicionar à biblioteca' }).click()
    await page.getByRole('menuitemcheckbox', { name: 'Lendo' }).click()
    await expect(page.getByRole('button', { name: 'Biblioteca: Lendo' })).toBeVisible()
    const favorite = page.getByRole('button', { name: 'Favorita' })
    await expect(favorite).toHaveAttribute('aria-pressed', 'false')
    await favorite.click()
    await expect(favorite).toHaveAttribute('aria-pressed', 'true')

    await page.getByRole('link', { name: 'Começar a ler' }).click()
    await expect(page.locator('.mode-vertical')).toBeVisible()
    await page.getByAltText('Página 4 de 6').scrollIntoViewIfNeeded()
    await expect(page.locator('.count')).toHaveText(/4 \/ 6/)
    await expect(page.getByText('Progresso salvo')).toBeVisible({ timeout: 10_000 })

    await page.reload()
    await expect(page.locator('.count')).toHaveText(/4 \/ 6/)

    // keyboard shortcut "S" opens the settings (the bars may be hidden by now)
    await page.keyboard.press('s')
    const settings = page.getByRole('dialog', { name: 'Ajustes de leitura' })
    await settings.getByLabel('Página a página').check()
    await settings.getByLabel('Direita → esquerda').check()
    await settings.getByLabel('Sépia').check()
    await page.keyboard.press('Escape')
    await expect(settings).toHaveCount(0)
    await expect(page.locator('.mode-paged')).toBeVisible()
    await page.keyboard.press('ArrowLeft') // right-to-left: left = next page
    await expect(page.locator('.count')).toHaveText(/5 \/ 6/)
    expect(await page.evaluate(() => document.documentElement.dataset.theme)).toBe('sepia')
    await page.keyboard.press('ArrowLeft')
    await page.keyboard.press('ArrowLeft')
    await expect(page.getByRole('button', { name: /Próximo: Capítulo 2/ })).toBeVisible()
    await expect(page.getByText('Progresso salvo')).toBeVisible({ timeout: 10_000 })

    // another device: progress comes from the server
    const phoneCtx = await browser.newContext({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true })
    const phone = await phoneCtx.newPage()
    const phoneErrors = trackErrors(phone)
    await phone.goto(`${READER_URL}/entrar`)
    await phone.getByLabel('E-mail ou usuário').fill(user)
    await phone.getByLabel('Senha', { exact: true }).fill('senha-segura-123')
    await phone.getByRole('button', { name: 'Entrar' }).click()
    await expect(phone.getByRole('heading', { name: 'Continuar lendo' })).toBeVisible()
    await expect(phone.getByRole('region', { name: 'Continuar lendo' })).toContainText('Próximo: cap. 2')
    await phone.getByRole('region', { name: 'Continuar lendo' }).getByRole('link', { name: /Jardim de Neon/ }).click()
    await expect(phone.locator('.count')).toHaveText(/1 \/ 6/)
    await phoneCtx.close()

    // the work page marks what was read and where to continue
    await page.goto(`${READER_URL}/obras/jardim-de-neon`)
    await expect(page.getByRole('link', { name: 'Continuar · Cap. 2' })).toBeVisible()
    const chapters = page.getByRole('region', { name: /Capítulos/ })
    await expect(chapters.getByRole('link', { name: /Capítulo 1/ })).toContainText('Lido')
    await expect(chapters.getByRole('link', { name: /Capítulo 2/ })).toHaveAttribute('aria-current', 'step')

    await page.goto(`${READER_URL}/biblioteca?aba=historico`)
    await expect(page.getByText('Jardim de Neon').first()).toBeVisible()
    await page.goto(`${READER_URL}/perfil`)
    await expect(page.getByText('Capítulos iniciados')).toBeVisible()

    expect([...errors, ...phoneErrors]).toEqual([])
  })

  test('unavailable content and invalid sign-in show friendly states', async ({ page }) => {
    const errors = trackErrors(page)
    await page.goto(`${READER_URL}/ler/00000000-0000-7000-8000-000000000000`)
    await expect(page.getByRole('heading', { name: 'Capítulo indisponível' })).toBeVisible()

    const { login } = await registerReader()
    await page.goto(`${READER_URL}/entrar`)
    await page.getByLabel('E-mail ou usuário').fill(login)
    await page.getByLabel('Senha', { exact: true }).fill('senha-errada-000')
    await page.getByRole('button', { name: 'Entrar' }).click()
    await expect(page.getByRole('alert')).toBeVisible()
    expect(errors).toEqual([])
  })

  test('draft works are not reachable by readers', async ({ page }) => {
    // seeded draft work (fictional)
    await page.goto(`${READER_URL}/obras/rascunho-sem-titulo`)
    await expect(page.getByRole('heading', { name: 'Obra não encontrada' })).toBeVisible()
  })
})
