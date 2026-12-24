import { expect, test, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, READER_URL } from '../env'
import { apiToken, expectAccessible, gql, trackErrors, uniqueName } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required to open the panel')

const PHONE = { width: 320, height: 640 }
const fits = async (page: Page) => expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(PHONE.width)

// the pages belong to the whole site: leave the original, even on failure
test.afterEach(async () => {
  await gql('mutation { saveSitePage(page: PRIVACY) { body } }', {}, await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD))
})

test('the text of a page, from the panel to the site', async ({ page, browser }) => {
  test.setTimeout(90_000)
  const errors = trackErrors(page)
  await page.setViewportSize(PHONE)
  await page.goto(`${ADMIN_URL}/entrar`)
  await page.getByLabel('E-mail ou usuário').fill(ADMIN_LOGIN)
  await page.getByLabel('Senha', { exact: true }).fill(ADMIN_PASSWORD)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await page.waitForURL(u => !u.pathname.startsWith('/entrar'))

  await page.goto(`${ADMIN_URL}/paginas`)
  await page.getByRole('tab', { name: 'Privacidade' }).click()
  const text = page.getByLabel('Texto de “Privacidade”')
  await expect(text).toHaveValue(/Guardamos só o necessário/)
  await expect(page.getByRole('button', { name: 'Publicar' })).toBeDisabled()
  const title = uniqueName('Parte ')
  const filler = Array.from({ length: 30 }, (_, i) => `Parágrafo ${i}.`).join('\n\n')
  await text.fill(`Oi, **você**. Veja os [termos](/termos).\n\n${filler}\n\n## ${title}\n- <img src=x onerror=alert(1)>\n- [não](javascript:alert(1))\n\n## Anúncios\nFim.`)
  await expect(page.getByRole('region', { name: 'Prévia de Privacidade' })).toContainText(title)
  await expectAccessible(page, 'pages in the panel')
  await fits(page)
  // leaving asks first
  await page.getByRole('tab', { name: 'Sobre' }).click()
  await page.getByRole('tab', { name: 'Privacidade' }).click()
  await expect(text).toHaveValue(new RegExp(title))
  await page.getByRole('button', { name: 'Publicar' }).click()
  await expect(page.getByText('Página publicada.')).toBeVisible()

  // old links to the part that was in the terms still arrive
  const reader = await (await browser.newContext({ viewport: PHONE })).newPage()
  const readerErrors = trackErrors(reader)
  await reader.goto(`${READER_URL}/termos#anuncios`)
  await expect(reader).toHaveURL(`${READER_URL}/privacidade#anuncios`)
  await expect(reader.getByRole('heading', { name: 'Anúncios', level: 2 })).toBeInViewport()
  await expect(reader.getByRole('heading', { name: title })).toBeVisible()
  await expect(reader.getByText('<img src=x onerror=alert(1)>')).toBeVisible()
  await expect(reader.getByRole('link', { name: 'não' })).toHaveCount(0)
  for (const theme of ['light', 'sepia', 'dark']) {
    await reader.evaluate(t => document.documentElement.setAttribute('data-theme', t), theme)
    await expectAccessible(reader, `privacy, ${theme}`)
  }
  await fits(reader)
  await reader.getByRole('article').getByRole('link', { name: 'termos' }).click()
  await expect(reader.getByRole('heading', { level: 1, name: 'Termos de uso' })).toBeVisible()
  await expect(reader.getByRole('heading', { name: 'Moedas', level: 2 })).toBeVisible()
  await expectAccessible(reader, 'terms')
  await fits(reader)
  expect(readerErrors).toEqual([])

  await page.getByRole('button', { name: 'Voltar ao original' }).click()
  await page.getByRole('dialog').or(page.getByRole('alertdialog')).getByRole('button', { name: 'Voltar ao original' }).click()
  await expect(text).toHaveValue(/Guardamos só o necessário/)
  await expectAccessible(page, 'the original again')
  expect(errors).toEqual([])
})
