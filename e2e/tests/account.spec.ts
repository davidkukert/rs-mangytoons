import { expect, test, type Page } from '@playwright/test'
import { READER_URL } from '../env'
import { expectAccessible, gql, registerReader, trackErrors } from '../helpers'

const WORKS = {
  lamina: '0193f000-0000-7000-8000-000000000501',
  jardim: '0193f000-0000-7000-8000-000000000502',
  dragao: '0193f000-0000-7000-8000-000000000503',
  cafe: '0193f000-0000-7000-8000-000000000504',
}

async function signIn(page: Page, login: string, password: string) {
  await page.goto(`${READER_URL}/entrar`)
  await page.getByLabel('E-mail ou usuário').fill(login)
  await page.getByLabel('Senha', { exact: true }).fill(password)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await expect(page.getByRole('button', { name: 'Leitora E2E' })).toBeVisible()
}

/** A reader with three works in the library (two "Lendo", one "Quero ler"). */
async function readerWithLibrary() {
  const creds = await registerReader()
  const { login } = await gql<{ login: { accessToken: string } }>(
    'mutation($l: String!, $p: String!) { login(input: { login: $l, password: $p }) { accessToken } }',
    { l: creds.login, p: creds.password },
  )
  const set = 'mutation($w: ID!, $s: LibraryStatus!) { setLibraryStatus(workId: $w, status: $s) { status } }'
  for (const [w, s] of [[WORKS.dragao, 'READING'], [WORKS.cafe, 'PLAN_TO_READ'], [WORKS.lamina, 'READING']] as const) {
    await gql(set, { w, s }, login.accessToken)
  }
  return creds
}

test.describe('account screens', () => {
  test('sign in: field errors, show password and friendly failure', async ({ page }) => {
    const errors = trackErrors(page)
    await page.goto(`${READER_URL}/entrar`)
    await expect(page.getByRole('heading', { level: 1, name: 'Entrar' })).toBeVisible()
    await expectAccessible(page, 'sign in')

    // empty form: an error under each field and the focus on the first one
    await page.getByRole('button', { name: 'Entrar' }).click()
    const login = page.getByLabel('E-mail ou usuário')
    await expect(login).toBeFocused()
    await expect(login).toHaveAccessibleDescription('Informe seu e-mail ou nome de usuário.')
    await expect(page.getByLabel('Senha', { exact: true })).toHaveAttribute('aria-invalid', 'true')
    await expectAccessible(page, 'sign in with errors')

    // show/hide password
    const password = page.getByLabel('Senha', { exact: true })
    await password.fill('segredo-123')
    await expect(password).toHaveAttribute('type', 'password')
    const toggle = page.getByRole('button', { name: 'Mostrar a senha' })
    await toggle.click()
    await expect(toggle).toHaveAttribute('aria-pressed', 'true')
    await expect(password).toHaveAttribute('type', 'text')
    await toggle.click()
    await expect(password).toHaveAttribute('type', 'password')

    await login.fill('ninguem-por-aqui')
    await page.getByRole('button', { name: 'Entrar' }).click()
    await expect(page.getByRole('alert')).toHaveText('E-mail/usuário ou senha incorretos.')
    expect(errors).toEqual([])
  })

  test('sign up checks each field like the API and rates the password', async ({ page }) => {
    await page.goto(`${READER_URL}/cadastro`)
    await page.getByLabel('E-mail').fill('ana@')
    await page.getByLabel('Nome de usuário').fill('jo')
    const password = page.getByLabel('Senha', { exact: true })
    await password.fill('curta1')
    await expect(page.getByText('Força da senha: Fraca')).toBeVisible()
    await page.getByRole('button', { name: 'Criar conta' }).click()
    await expect(page.getByLabel('E-mail')).toBeFocused()
    await expect(page.getByLabel('E-mail')).toHaveAccessibleDescription('Confira o e-mail: ele parece incompleto.')
    await expect(page.getByLabel('Nome de usuário')).toHaveAccessibleDescription(/Use de 3 a 32 caracteres/)
    await expect(password).toHaveAccessibleDescription(/ao menos 10 caracteres/)

    await password.fill('lua-cheia-2026')
    await expect(page.getByText('Força da senha: Boa')).toBeVisible()
    await expect(page.getByRole('listitem').filter({ hasText: '10 caracteres ou mais' })).toHaveClass(/ok/)
    await expectAccessible(page, 'sign up')
  })

  test('password recovery and an invalid reset link', async ({ page }) => {
    await page.goto(`${READER_URL}/recuperar-senha`)
    await page.getByRole('button', { name: 'Enviar link' }).click()
    await expect(page.getByLabel('E-mail da conta')).toHaveAccessibleDescription('Informe o e-mail.')
    await page.getByLabel('E-mail da conta').fill('alguem@example.com')
    await page.getByRole('button', { name: 'Enviar link' }).click()
    await expect(page.getByRole('status').filter({ hasText: 'Se existir uma conta' })).toContainText('alguem@example.com')
    await expectAccessible(page, 'recovery sent')

    await page.goto(`${READER_URL}/redefinir-senha`)
    await expect(page.getByRole('alert')).toContainText('Link inválido.')
    await expect(page.getByRole('link', { name: 'Solicitar novo link' })).toBeVisible()
  })

  test('account screens fit a phone', async ({ page }) => {
    await page.setViewportSize({ width: 360, height: 740 })
    for (const path of ['/entrar', '/cadastro', '/recuperar-senha']) {
      await page.goto(`${READER_URL}${path}`)
      await expect(page.locator('h1')).toBeVisible()
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(360)
    }
  })
})

test.describe('library', () => {
  test('sections, status counts, sorting and empty states', async ({ page }) => {
    const errors = trackErrors(page)
    const { login, password } = await readerWithLibrary()
    await signIn(page, login, password)
    await page.goto(`${READER_URL}/biblioteca`)

    const sections = page.getByRole('navigation', { name: 'Seções da biblioteca' })
    await expect(sections.getByRole('link', { name: /Biblioteca/ })).toHaveAttribute('aria-current', 'page')
    await expect(sections.getByRole('link', { name: /Biblioteca/ })).toContainText('3')
    const filters = page.getByRole('group', { name: 'Filtrar por status' })
    await expect(filters.getByRole('button', { name: /Lendo/ })).toContainText('2')
    await expect(filters.getByRole('button', { name: /Todas/ })).toHaveAttribute('aria-pressed', 'true')

    const cards = page.getByRole('list', { name: 'Obras da biblioteca' }).getByRole('heading', { level: 3 })
    // most recently changed first (A Lâmina was the last one added)
    await expect(cards.first()).toHaveText('A Lâmina do Crepúsculo')
    await page.getByLabel('Ordenar').selectOption('TITLE_ASC')
    await expect(page).toHaveURL(/ordem=TITLE_ASC/)
    await expect(cards).toHaveText(['A Lâmina do Crepúsculo', 'Café na Lua', 'O Último Dragão de Jade'])
    await page.getByLabel('Ordenar').selectOption('LATEST_CHAPTER')
    await expect(page).toHaveURL(/ordem=LATEST_CHAPTER/)
    await expect(cards).toHaveCount(3)

    await filters.getByRole('button', { name: /Quero ler/ }).click()
    await expect(filters.getByRole('button', { name: /Quero ler/ })).toHaveAttribute('aria-pressed', 'true')
    await expect(cards).toHaveText(['Café na Lua'])
    await expectAccessible(page, 'library')

    // a status without works: a way back to everything
    await filters.getByRole('button', { name: /Pausada/ }).click()
    await expect(page.getByText('Nenhuma obra em "Pausada"', { exact: true })).toBeVisible()
    await page.getByRole('button', { name: 'Ver todas' }).click()
    await expect(filters.getByRole('button', { name: /Todas/ })).toHaveAttribute('aria-pressed', 'true')

    // on a phone the status chips scroll sideways without widening the page
    await page.setViewportSize({ width: 390, height: 844 })
    await expect(filters).toBeVisible()
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390)
    await page.setViewportSize({ width: 1280, height: 800 })

    await sections.getByRole('link', { name: /Favoritos/ }).click()
    await expect(page.getByText('Nenhuma favorita ainda', { exact: true })).toBeVisible()
    await expect(page.getByRole('link', { name: 'Explorar o catálogo' })).toBeVisible()
    expect(errors).toEqual([])
  })

  test('history grouped by day and cleared after confirmation', async ({ page }) => {
    const { login, password } = await readerWithLibrary()
    await signIn(page, login, password)
    await page.goto(`${READER_URL}/obras/jardim-de-neon`)
    await page.getByRole('link', { name: 'Começar a ler' }).click()
    await expect(page.getByAltText(/^Página \d+ de \d+$/).first()).toBeVisible()
    await expect(page.getByRole('status').filter({ hasText: 'Progresso salvo' })).toBeAttached()

    await page.goto(`${READER_URL}/biblioteca?aba=historico`)
    const today = page.getByRole('region', { name: 'Hoje' })
    await expect(today.getByRole('link', { name: /Jardim de Neon/ })).toContainText('Capítulo 1')
    await expectAccessible(page, 'history')

    await page.getByRole('button', { name: 'Limpar histórico' }).click()
    const dialog = page.getByRole('dialog', { name: 'Apagar o histórico?' })
    await expect(dialog).toContainText('O progresso de cada obra')
    await dialog.getByRole('button', { name: 'Apagar histórico' }).click()
    await expect(page.getByText('Histórico apagado').first()).toBeVisible()
    await expect(page.getByText('Nada lido por aqui', { exact: true })).toBeVisible()
  })
})

test.describe('profile', () => {
  test('name, password, preferences and sessions with feedback', async ({ page }) => {
    const errors = trackErrors(page)
    const { login, password } = await registerReader()
    await signIn(page, login, password)
    await page.goto(`${READER_URL}/perfil`)
    await expect(page.getByRole('heading', { level: 1, name: 'Leitora E2E' })).toBeVisible()
    await expect(page.getByText('Capítulos iniciados')).toBeVisible()
    await expectAccessible(page, 'profile')

    // signed-in screens on a very narrow phone: nothing beyond the right margin
    const size = page.viewportSize()!
    await page.setViewportSize({ width: 320, height: 640 })
    for (const path of ['/biblioteca', '/obras/jardim-de-neon', '/perfil']) {
      await page.goto(`${READER_URL}${path}`)
      await expect(page.getByRole('heading', { level: 1 }).first()).toBeVisible()
      await page.waitForLoadState('networkidle')
      expect(await page.evaluate(() => document.documentElement.scrollWidth), path).toBeLessThanOrEqual(320)
      const account = (await page.getByRole('banner').getByRole('button', { name: /^Conta de/ }).boundingBox())!
      expect(account.x + account.width, path).toBeLessThanOrEqual(320 - 8)
    }
    await page.setViewportSize(size)

    // display name
    await page.getByLabel('Nome de exibição').fill('Leitora Renomeada')
    await page.getByRole('button', { name: 'Salvar nome' }).click()
    await expect(page.getByText('Nome atualizado').first()).toBeVisible()
    await expect(page.getByRole('button', { name: 'Leitora Renomeada' })).toBeVisible()

    // password: checks before sending and a clear message for a wrong current password
    await page.getByLabel('Senha atual').fill('senha-errada-000')
    await page.getByLabel('Nova senha').fill('senha-errada-000')
    await page.getByRole('button', { name: 'Alterar senha' }).click()
    await expect(page.getByLabel('Nova senha')).toHaveAccessibleDescription(/diferente da atual/)
    await page.getByLabel('Nova senha').fill('outra-senha-2026')
    await page.getByRole('button', { name: 'Alterar senha' }).click()
    await expect(page.getByLabel('Senha atual')).toHaveAccessibleDescription('Senha atual incorreta.')
    await page.getByLabel('Senha atual').fill(password)
    await page.getByRole('button', { name: 'Alterar senha' }).click()
    await expect(page.getByText('Senha alterada').first()).toBeVisible()
    await expect(page.getByLabel('Senha atual')).toHaveValue('')

    // site theme preference applies at once
    await page.getByLabel('Tema do site').selectOption('light')
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')

    // sessions: this device first; leaving everywhere asks first
    const sessions = page.getByRole('region', { name: 'Sessões ativas' })
    await expect(sessions.getByRole('listitem').first()).toContainText('Este dispositivo')
    await page.getByRole('button', { name: 'Sair de todos os dispositivos' }).click()
    const dialog = page.getByRole('dialog', { name: 'Sair de todos os dispositivos?' })
    await dialog.getByRole('button', { name: 'Cancelar' }).click()
    await expect(dialog).toHaveCount(0)
    await page.getByRole('button', { name: 'Sair de todos os dispositivos' }).click()
    await page.getByRole('dialog').getByRole('button', { name: 'Sair de todos' }).click()
    await expect(page).toHaveURL(/\/entrar/)
    expect(errors).toEqual([])
  })
})
