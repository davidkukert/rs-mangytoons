import { readFileSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, READER_URL } from '../env'
import { apiToken, expectAccessible, gql, publishChapter, registerReader, trackErrors, uniqueName } from '../helpers'

// needs PAYMENTS=pretend in the API
test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required to open the panel')

const PHONE = { width: 320, height: 640 }
const width = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth)

async function signIn(page: Page, url: string, login: string, password: string) {
  await page.goto(`${url}/entrar`)
  await page.getByLabel('E-mail ou usuário').fill(login)
  await page.getByLabel('Senha', { exact: true }).fill(password)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await page.waitForURL(u => !u.pathname.startsWith('/entrar'))
}

test('paid access: selling, buying with Pix, reading first and giving up', async ({ page, browser }) => {
  test.setTimeout(90_000)
  const errors = trackErrors(page)
  const token = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD!)
  const plan = uniqueName('Plano ')
  const { createWork: work } = await gql<{ createWork: { id: string, slug: string } }>(
    'mutation($t: String!) { createWork(input: { title: $t, type: MANGA }) { id slug } }', { t: uniqueName('Antecipada ') }, token)

  // the panel, on a phone
  const admin = await (await browser.newContext({ viewport: PHONE })).newPage()
  const adminErrors = trackErrors(admin)
  await signIn(admin, ADMIN_URL, ADMIN_LOGIN, ADMIN_PASSWORD!)
  await admin.goto(`${ADMIN_URL}/assinaturas?aba=configuracao`)
  await admin.getByLabel('Nome ou razão social').fill('Loja de Teste')
  await admin.getByLabel('CPF ou CNPJ').fill('111')
  await admin.getByLabel('Endereço').fill('Rua de Teste, 1, São Paulo, SP')
  await admin.getByLabel('E-mail de atendimento').fill('loja@example.com')
  await admin.getByRole('checkbox', { name: 'Assinaturas, moedas e capítulos pagos' }).check()
  await admin.getByRole('button', { name: 'Salvar' }).click()
  await expect(admin.getByText('Informe um CPF')).toBeVisible()
  await admin.getByLabel('CPF ou CNPJ').fill('529.982.247-25')
  await admin.getByRole('button', { name: 'Salvar' }).click()
  await expect(admin.getByText('Configuração salva.')).toBeVisible()
  await expectAccessible(admin, 'seller form')

  await admin.getByRole('tab', { name: 'Planos' }).click()
  await admin.getByRole('button', { name: 'Novo plano' }).click()
  await admin.getByLabel('Nome').fill(plan)
  await admin.getByRole('button', { name: 'Salvar' }).click()
  await expect(admin.getByText('Digite um preço')).toBeVisible()
  await admin.getByLabel('Preço em reais').fill('9,90')
  await expectAccessible(admin, 'plan dialog')
  await admin.getByRole('button', { name: 'Salvar' }).click()
  await expect(admin.getByRole('button', { name: `Editar o plano ${plan}` })).toBeVisible()

  // new chapters of the work first for subscribers
  await admin.goto(`${ADMIN_URL}/obras/${work.id}?aba=conteudo`)
  const early = admin.getByRole('region', { name: 'Capítulos pagos' })
  await early.getByLabel('Confirmo que o titular').check()
  await early.getByRole('button', { name: 'Ligar' }).click()
  await expect(early.getByText('Só assinantes · grátis em 7 dias')).toBeVisible()
  const chapter = await publishChapter(token, work.id, 1)
  await gql('mutation($id: ID!) { publishWork(id: $id) { id } }', { id: work.id }, token)
  expect(await width(admin)).toBe(PHONE.width)

  // the reader meets the chapter and buys
  await page.setViewportSize(PHONE)
  const reader = await registerReader()
  await signIn(page, READER_URL, reader.login, reader.password)
  await page.goto(`${READER_URL}/obras/${work.slug}`)
  await page.getByRole('link', { name: /Capítulo 1.*Assinantes/ }).click()
  await expect(page.getByRole('heading', { name: 'Por enquanto, só para assinantes' })).toBeVisible()
  await expectAccessible(page, 'locked chapter')
  await page.getByRole('link', { name: 'Ler agora como assinante' }).click()
  await page.getByRole('radio', { name: plan }).check()
  await expect(page.getByText('Loja de Teste · 529.982.247-25')).toBeVisible()
  await page.getByRole('button', { name: /Pagar .*9,90 com Pix/ }).click()
  await expect(page.getByText('Para comprar, aceite os termos.')).toBeVisible()
  await page.getByLabel('Li e aceito os termos').check()
  await page.getByLabel('Renovar: preparar').check()
  await expectAccessible(page, 'plans')
  expect(await width(page)).toBe(PHONE.width)
  await page.getByRole('button', { name: /Pagar .*9,90 com Pix/ }).click()

  await page.getByRole('button', { name: 'Pagar' }).click()
  await page.waitForURL(/\/assinatura\?pedido=/)
  await expect(page.getByRole('heading', { name: 'Pagamento confirmado' })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Você é assinante' })).toBeVisible()
  await expect(page.getByText('Renovação ligada')).toBeVisible()
  await page.getByRole('button', { name: 'Desligar renovação' }).click()
  await expect(page.getByRole('button', { name: /Ligar renovação/ })).toBeVisible()
  await expectAccessible(page, 'subscriber')
  expect(await width(page)).toBe(PHONE.width)
  await page.goto(`${READER_URL}/ler/${chapter}`)
  await expect(page.locator('[data-page="1"]')).toBeVisible()

  // the panel sees the sale
  await admin.goto(`${ADMIN_URL}/assinaturas`)
  await admin.getByLabel('Nome de usuário ou número').fill(reader.login)
  await admin.getByRole('button', { name: 'Buscar' }).click()
  await expect(admin.getByRole('button', { name: `Devolver o pagamento de ${reader.login}` })).toBeVisible()
  await expectAccessible(admin, 'sales')
  expect(await width(admin)).toBe(PHONE.width)

  // giving up gives the money back and closes the chapter
  await page.goto(`${READER_URL}/assinatura`)
  await page.getByRole('button', { name: /Desistir da compra de/ }).click()
  await expectAccessible(page, 'giving up')
  await page.getByRole('button', { name: 'Desistir e receber de volta' }).click()
  await expect(page.getByText('Devolvido ·')).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Você é assinante' })).toHaveCount(0)
  await page.goto(`${READER_URL}/ler/${chapter}`)
  await expect(page.getByRole('heading', { name: 'Por enquanto, só para assinantes' })).toBeVisible()

  // a courtesy opens it again; then the chapter is free for all
  await admin.goto(`${ADMIN_URL}/assinaturas?aba=cortesias`)
  await admin.getByLabel('Nome de usuário ou e-mail').fill(reader.login)
  await admin.getByRole('button', { name: 'Dar acesso' }).click()
  await expect(admin.getByRole('button', { name: `Encerrar a cortesia de ${reader.login}` })).toBeVisible()
  await expectAccessible(admin, 'courtesies')
  await page.reload()
  await expect(page.locator('[data-page="1"]')).toBeVisible()
  await admin.goto(`${ADMIN_URL}/obras/${work.id}?aba=conteudo`)
  await admin.getByRole('button', { name: 'Liberar o capítulo 1 para todos' }).click()
  await admin.locator('dialog[open]').getByRole('button', { name: 'Liberar para todos' }).click()
  await expect(admin.getByText('Capítulo liberado para todos.')).toBeVisible()

  await gql('mutation($id: ID!) { deleteWork(id: $id) { id } }', { id: work.id }, token)
  await admin.context().close()
  expect([...errors, ...adminErrors]).toEqual([])
})

test('own data: downloading it and deleting the account', async ({ page }) => {
  const errors = trackErrors(page)
  await page.setViewportSize(PHONE)
  const reader = await registerReader()
  await signIn(page, READER_URL, reader.login, reader.password)
  await page.goto(`${READER_URL}/perfil`)
  const region = page.getByRole('region', { name: 'Seus dados' })
  const [file] = await Promise.all([page.waitForEvent('download'), region.getByRole('button', { name: 'Baixar meus dados' }).click()])
  const copy = JSON.parse(readFileSync(await file.path(), 'utf8')) as { conta: { usuario: string } }
  expect(copy.conta.usuario).toBe(reader.login)

  await region.getByRole('button', { name: 'Excluir minha conta' }).click()
  await expectAccessible(page, 'deleting the account')
  expect(await width(page)).toBe(PHONE.width)
  await page.getByLabel('Sua senha').fill('outra-senha-123')
  await page.getByRole('button', { name: 'Excluir para sempre' }).click()
  await expect(page.getByText('Senha incorreta.')).toBeVisible()
  await page.getByLabel('Sua senha').fill(reader.password)
  await page.getByRole('button', { name: 'Excluir para sempre' }).click()
  await expect(page.getByText('Conta excluída', { exact: true })).toBeVisible()
  await expect(gql('mutation($l: String!, $p: String!) { login(input: { login: $l, password: $p }) { accessToken } }', { l: reader.login, p: reader.password })).rejects.toThrow()

  await page.goto(`${READER_URL}/termos#privacidade`)
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
  await expectAccessible(page, 'terms')
  expect(await width(page)).toBe(PHONE.width)
  expect(errors).toEqual([])
})
