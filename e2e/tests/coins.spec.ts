import { expect, test, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, READER_URL } from '../env'
import { apiToken, expectAccessible, gql, publishChapter, registerReader, trackErrors, uniqueName } from '../helpers'

// needs PAYMENTS=pretend in the API
test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required to open the panel')

const PHONE = { width: 320, height: 640 }
const fits = async (page: Page) => expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(PHONE.width)

async function signIn(page: Page, url: string, login: string, password: string) {
  await page.goto(`${url}/entrar`)
  await page.getByLabel('E-mail ou usuário').fill(login)
  await page.getByLabel('Senha', { exact: true }).fill(password)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await page.waitForURL(u => !u.pathname.startsWith('/entrar'))
}

test('coins: selling, buying, opening a chapter and giving up', async ({ page, browser }) => {
  test.setTimeout(90_000)
  const errors = trackErrors(page)
  const token = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD!)
  const pack = uniqueName('Pacote ')
  const { createWork: work } = await gql<{ createWork: { id: string, slug: string } }>(
    'mutation($t: String!) { createWork(input: { title: $t, type: MANGA }) { id slug } }', { t: uniqueName('Moedas ') }, token)
  const settings = { salesEnabled: true, sellerName: 'Loja de Teste', sellerDocument: '529.982.247-25', sellerAddress: 'Rua de Teste, 1', sellerEmail: 'loja@example.com' }
  await gql('mutation($i: BillingSettingsInput!) { saveBillingSettings(input: $i) { salesEnabled } }', { i: settings }, token)
  const already = await publishChapter(token, work.id, 1)

  // the panel, on a phone: a package and the price of the work
  const admin = await (await browser.newContext({ viewport: PHONE })).newPage()
  const adminErrors = trackErrors(admin)
  await signIn(admin, ADMIN_URL, ADMIN_LOGIN, ADMIN_PASSWORD!)
  await admin.goto(`${ADMIN_URL}/assinaturas?aba=moedas`)
  await admin.getByRole('button', { name: 'Novo pacote' }).click()
  await admin.getByLabel('Nome', { exact: true }).fill(pack)
  await admin.getByRole('spinbutton', { name: 'Moedas' }).fill('10')
  await admin.getByLabel('Preço em reais').fill('5,00')
  await expectAccessible(admin, 'package dialog')
  await admin.getByRole('button', { name: 'Salvar' }).click()
  await expect(admin.getByRole('button', { name: `Editar o pacote ${pack}` })).toBeVisible()

  await admin.goto(`${ADMIN_URL}/obras/${work.id}?aba=conteudo`)
  const paid = admin.getByRole('region', { name: 'Capítulos pagos' })
  await paid.getByLabel('Vender também por moedas').check()
  await paid.getByLabel('Moedas por capítulo').fill('4')
  await paid.getByLabel('Ficam grátis depois').uncheck()
  await paid.getByLabel('Confirmo que o titular').check()
  await paid.getByRole('button', { name: 'Ligar' }).click()
  await expect(paid.getByText('4 moedas · sem data para ficar grátis')).toBeVisible()
  // one that is already out
  await paid.getByRole('button', { name: 'Tornar pagos os já publicados' }).click()
  await admin.getByRole('checkbox', { name: 'Capítulo 1' }).check()
  await expectAccessible(admin, 'choosing published chapters')
  await admin.getByRole('button', { name: 'Tornar pagos (1)' }).click()
  await expect(paid.getByText('Capítulo 1: sem data para ficar grátis')).toBeVisible()
  await fits(admin)
  const second = await publishChapter(token, work.id, 2)
  await gql('mutation($id: ID!) { publishWork(id: $id) { id } }', { id: work.id }, token)

  // a visitor sees the price; signed in, there is nothing to pay with yet
  await page.setViewportSize(PHONE)
  const reader = await registerReader()
  await page.goto(`${READER_URL}/ler/${already}`)
  await expect(page.getByRole('heading', { name: 'Capítulo pago' })).toBeVisible()
  await expect(page.getByRole('link', { name: 'Entrar na minha conta' })).toBeVisible()
  await signIn(page, READER_URL, reader.login, reader.password)
  await page.goto(`${READER_URL}/obras/${work.slug}`)
  await page.getByRole('link', { name: /Capítulo 1.*4 moedas/ }).click()
  await expect(page.getByText('Seu saldo: 0 moedas.')).toBeVisible()
  await expect(page.getByText('Este capítulo não tem data para ficar grátis.')).toBeVisible()
  await expectAccessible(page, 'paid chapter')
  await fits(page)
  await page.getByRole('link', { name: 'Comprar moedas' }).click()

  // buying
  await page.getByRole('radio', { name: pack }).check()
  await page.getByRole('button', { name: /Pagar .*5,00 com Pix/ }).click()
  await expect(page.getByText('Para comprar, aceite os termos.')).toBeVisible()
  await page.getByLabel('Li e aceito os termos').check()
  await expectAccessible(page, 'packages')
  await fits(page)
  await page.getByRole('button', { name: /Pagar .*5,00 com Pix/ }).click()
  await page.getByRole('button', { name: 'Pagar' }).click()
  await page.waitForURL(/\/moedas\?pedido=/)
  await expect(page.getByRole('heading', { name: 'Pagamento confirmado' })).toBeVisible()
  await expect(page.getByRole('region', { name: 'Saldo' }).getByText('10 moedas')).toBeVisible()
  await expect(page.getByRole('button', { name: /Desistir da compra de/ })).toBeVisible()
  await expectAccessible(page, 'wallet')
  await fits(page)

  // opening always asks first
  await page.goto(`${READER_URL}/ler/${already}`)
  await page.getByRole('button', { name: 'Liberar por 4 moedas' }).click()
  await expect(page.getByText('Saldo depois: 6 moedas.')).toBeVisible()
  await expectAccessible(page, 'opening a chapter')
  await page.getByRole('button', { name: 'Agora não' }).click()
  await page.getByRole('button', { name: 'Liberar por 4 moedas' }).click()
  await page.getByRole('button', { name: 'Liberar e ler' }).click()
  await expect(page.locator('[data-page="1"]')).toBeVisible()
  await page.goto(`${READER_URL}/obras/${work.slug}`)
  await expect(page.getByRole('link', { name: /Capítulo 1.*Liberado/ })).toBeVisible()

  // the price changes while the page is open: nothing is spent
  await page.goto(`${READER_URL}/ler/${second}`)
  await page.getByRole('button', { name: 'Liberar por 4 moedas' }).click()
  await gql('mutation($w: ID!) { setPaidChapters(workId: $w, input: { coins: 5, authorized: true }) }', { w: work.id }, token)
  await page.getByRole('button', { name: 'Liberar e ler' }).click()
  await expect(page.getByText('Nada foi gasto. Confira o preço e tente de novo.', { exact: true })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Liberar por 5 moedas' })).toBeVisible()

  // some were used: giving up is with the team
  await page.goto(`${READER_URL}/moedas`)
  await expect(page.getByText(/Liberou .*Capítulo 1/)).toBeVisible()
  await expect(page.getByText('−4 moedas')).toBeVisible()
  await expect(page.getByRole('button', { name: /Desistir da compra de/ })).toHaveCount(0)

  // the team gives them back
  await admin.goto(`${ADMIN_URL}/assinaturas?aba=moedas`)
  await admin.getByLabel('Nome de usuário ou e-mail').fill(reader.login)
  await admin.getByRole('button', { name: 'Ver carteira' }).click()
  await expect(admin.getByText('6 de compras e 0 de cortesia')).toBeVisible()
  await admin.getByRole('region', { name: 'Carteira de um leitor' }).getByRole('spinbutton', { name: 'Moedas' }).fill('3')
  await admin.getByLabel('Motivo (o leitor vê)').fill('Desculpas')
  await admin.getByRole('button', { name: 'Confirmar' }).click()
  await expect(admin.getByText('6 de compras e 3 de cortesia')).toBeVisible()
  await expectAccessible(admin, 'wallet of a reader')
  await fits(admin)
  await page.reload()
  await expect(page.getByText('Presente do site: Desculpas')).toBeVisible()

  await gql('mutation($id: ID!) { deleteWork(id: $id) { id } }', { id: work.id }, token)
  // the chapter went away while still paid: the coins came back
  await page.reload()
  await expect(page.getByRole('region', { name: 'Saldo' }).getByText('13 moedas')).toBeVisible()
  await admin.context().close()
  expect([...errors, ...adminErrors]).toEqual([])
})
