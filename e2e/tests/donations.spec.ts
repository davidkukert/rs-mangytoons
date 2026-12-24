import { expect, test, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, READER_URL } from '../env'
import { apiToken, expectAccessible, gql, trackErrors } from '../helpers'

// needs DONATIONS=pretend in the API
test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required to open the panel')

const PHONE = { width: 320, height: 640 }
const fits = async (page: Page) => expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(PHONE.width)
/** Other tests sell at the same time: what is on is only changed for this page. */
const pretendParts = (page: Page, parts: Record<string, boolean>) => page.route('**/graphql', async (route) => {
  if (!route.request().postData()?.includes('query SiteParts')) return route.fallback()
  const res = await route.fetch()
  const body = await res.json() as { data: { siteParts: object } }
  Object.assign(body.data.siteParts, parts)
  await route.fulfill({ response: res, json: body })
})

test('a donation, from the panel to the thanks, without leaving the site', async ({ page, browser }) => {
  test.setTimeout(90_000)
  const token = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD!)
  const admin = await (await browser.newContext({ viewport: PHONE })).newPage()
  const adminErrors = trackErrors(admin)
  await admin.goto(`${ADMIN_URL}/entrar`)
  await admin.getByLabel('E-mail ou usuário').fill(ADMIN_LOGIN)
  await admin.getByLabel('Senha', { exact: true }).fill(ADMIN_PASSWORD!)
  await admin.getByRole('button', { name: 'Entrar' }).click()
  await admin.waitForURL(u => !u.pathname.startsWith('/entrar'))
  await admin.goto(`${ADMIN_URL}/assinaturas?aba=configuracao`)
  await admin.getByRole('checkbox', { name: 'Receber doações' }).check()
  await expectAccessible(admin, 'what the site offers')
  await fits(admin)
  await admin.getByRole('button', { name: 'Salvar' }).click()
  await expect(admin.getByText('Configuração salva.')).toBeVisible()

  // no account, on a phone, with the sales off
  const errors = trackErrors(page)
  await page.setViewportSize(PHONE)
  await pretendParts(page, { sales: false })
  await page.goto(READER_URL)
  const footer = page.getByRole('contentinfo')
  await footer.getByRole('link', { name: 'Apoie o site' }).click()
  await expect(footer.getByRole('link', { name: /Assinatura|Moedas/ })).toHaveCount(0)
  await expect(page.getByRole('heading', { level: 1, name: 'Apoie o Mangytoons' })).toBeVisible()
  for (const theme of ['light', 'sepia', 'dark']) {
    await page.evaluate(t => document.documentElement.setAttribute('data-theme', t), theme)
    await expectAccessible(page, `giving, ${theme}`)
  }
  await fits(page)
  await page.getByRole('radio', { name: 'Outro valor' }).check()
  await page.getByLabel('Valor em reais').fill('0,50')
  await page.getByRole('button', { name: 'Doar R$ 0,50 com Pix' }).click()
  await expect(page.getByText('Informe um valor de R$ 1,00 a R$ 1.000,00.')).toBeVisible()
  await page.getByLabel('Valor em reais').fill('12,50')
  await page.getByRole('button', { name: 'Doar R$ 12,50 com Pix' }).click()

  // the page to pay is inside this one; a reload doesn't lose it
  const frame = page.frameLocator('iframe[title="Pagamento por Pix no LivePix"]')
  await expect(frame.getByText('Valor: R$ 12,50.')).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Doar R$ 12,50 com Pix' })).toBeInViewport({ ratio: 1 })
  await expectAccessible(page, 'paying')
  await fits(page)
  await page.reload()
  await expect(frame.getByText('Valor: R$ 12,50.')).toBeVisible()
  await frame.getByRole('button', { name: 'Pagar' }).click()
  await expect(page.getByRole('heading', { name: 'Recebemos sua doação. Obrigado!' })).toBeVisible({ timeout: 15_000 })
  await expect(page).toHaveURL(`${READER_URL}/apoiar`)
  await expectAccessible(page, 'thanks')

  // the terms only have what is on
  await page.goto(`${READER_URL}/termos#doacoes`)
  await expect(page.getByRole('heading', { name: 'Doações', level: 2 })).toBeInViewport()
  await expect(page.getByRole('heading', { name: /^(Assinatura|Moedas)$/ })).toHaveCount(0)
  await expect(page.getByText(/\{(vendas|doacoes|fim)\}/)).toHaveCount(0)

  // the panel, with the sales off, only shows how to turn them on
  await pretendParts(admin, { sales: false })
  await admin.goto(`${ADMIN_URL}/assinaturas`)
  await expect(admin.getByRole('tab')).toHaveText(['Configuração'])

  expect((await gql<{ siteParts: { donations: boolean } }>('{ siteParts { donations } }', {}, token)).siteParts.donations).toBe(true)
  expect([...errors, ...adminErrors]).toEqual([])
})
