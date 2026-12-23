import { expect, test, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, E2E_PREFIX } from '../env'
import { apiToken, confirmDialog, expectAccessible, gql, trackErrors, uniqueName } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required for admin tests')

async function signIn(page: Page, path: string) {
  await page.goto(`${ADMIN_URL}${path}`)
  await page.getByLabel('E-mail ou usuário').fill(ADMIN_LOGIN)
  await page.getByLabel('Senha').fill(ADMIN_PASSWORD)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await expect(page).toHaveURL(new RegExp(`${path}$`))
}

/** A still image of any size, drawn by the browser. */
async function png(page: Page, w: number, h: number) {
  const b64 = await page.evaluate(([w, h]) => {
    const c = document.createElement('canvas')
    c.width = w!
    c.height = h!
    const g = c.getContext('2d')!
    g.fillStyle = '#145a9e'
    g.fillRect(0, 0, w!, h!)
    return c.toDataURL('image/png').split(',')[1]!
  }, [w, h])
  return { name: `${w}x${h}.png`, mimeType: 'image/png', buffer: Buffer.from(b64, 'base64') }
}

let wasOn = false
test.beforeAll(async () => {
  const t = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  wasOn = (await gql<{ adsEnabled: boolean }>('{ adsEnabled }', {}, t)).adsEnabled
  await gql('mutation { setAdsEnabled(enabled: true) }', {}, t)
})
test.afterAll(async () => {
  const t = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  const { ads } = await gql<{ ads: { id: string, advertiser: string }[] }>('{ ads { id advertiser } }', {}, t)
  for (const a of ads.filter(a => a.advertiser.startsWith(E2E_PREFIX))) await gql('mutation($id: ID!) { deleteAd(id: $id) }', { id: a.id }, t)
  await gql('mutation($e: Boolean!) { setAdsEnabled(enabled: $e) }', { e: wasOn }, t)
})

test('an ad is created, previewed, paused and turned off with all the others', async ({ page }) => {
  const errors = trackErrors(page)
  const name = uniqueName(`${E2E_PREFIX} anunciante `)
  await signIn(page, '/anuncios')
  await page.getByRole('button', { name: 'Novo anúncio' }).click()
  const dialog = page.getByRole('dialog', { name: 'Novo anúncio' })

  // everything missing is said at once, and the first one gets the focus
  await dialog.getByRole('button', { name: 'Salvar' }).click()
  await expect(dialog.getByText('Escolha ao menos um lugar.')).toBeVisible()
  await expect(dialog.getByText('Confirme para salvar.')).toBeVisible()
  await expect(dialog.getByLabel('Anunciante')).toBeFocused()
  await expectAccessible(page, 'admin ad form')

  await dialog.getByLabel('Anunciante').fill(name)
  await dialog.getByLabel('Categoria').selectOption({ label: 'Livros e quadrinhos' })
  const desktop = dialog.getByLabel('Escolher a imagem para computador')
  await desktop.setInputFiles(await png(page, 300, 300))
  await expect(dialog.getByText(/A imagem tem 300 × 300 px/)).toBeVisible()
  await desktop.setInputFiles(await png(page, 970, 250))
  await dialog.getByLabel('Escolher a imagem para celular').setInputFiles(await png(page, 320, 100))
  await dialog.getByLabel('Texto alternativo').fill('Quadrinhos com desconto')
  await dialog.getByLabel('Link', { exact: false }).fill('https://example.com/')
  await expect(dialog.getByRole('img', { name: 'Quadrinhos com desconto' })).toHaveCount(2)
  await expect(dialog.getByRole('combobox', { name: 'Só em obras destes gêneros' })).toHaveCount(0)
  await dialog.getByLabel('Página da obra').check()
  await expect(dialog.getByRole('combobox', { name: 'Só em obras destes gêneros' })).toBeVisible()
  await dialog.getByLabel(/Confirmo que o anúncio não é/).check()
  await page.setViewportSize({ width: 320, height: 700 })
  expect(await dialog.locator('.ui-dialog-body').evaluate(e => e.scrollWidth <= e.clientWidth)).toBe(true)
  await page.setViewportSize({ width: 1280, height: 800 })
  await dialog.getByRole('button', { name: 'Salvar' }).click()
  await expect(dialog).toHaveCount(0)

  const row = page.getByRole('row').filter({ hasText: name })
  await expect(row).toContainText('No ar')
  await expectAccessible(page, 'admin ads')
  await row.getByRole('button', { name: 'Pausar' }).click()
  await expect(row).toContainText('Pausado')

  // a change without new images keeps them
  await row.getByRole('button', { name: 'Editar' }).click()
  const edit = page.getByRole('dialog', { name: 'Editar anúncio' })
  await edit.getByLabel('Peso').selectOption('4')
  await edit.getByLabel(/Confirmo que o anúncio não é/).check()
  await edit.getByRole('button', { name: 'Salvar' }).click()
  await expect(edit).toHaveCount(0)
  await expect(row).toContainText('Pausado')
  await expect(row.locator('img')).toBeVisible()

  await page.getByRole('button', { name: 'Desligar todos' }).click()
  await confirmDialog(page, 'Desligar todos')
  await expect(page.getByText('Os anúncios estão desligados: nenhum aparece no site.')).toBeVisible()
  await page.setViewportSize({ width: 320, height: 700 })
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320)
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.getByRole('button', { name: 'Ligar anúncios' }).click()
  await confirmDialog(page, 'Ligar')
  await expect(page.getByRole('button', { name: 'Desligar todos' })).toBeVisible()

  await row.getByRole('button', { name: 'Excluir' }).click()
  await confirmDialog(page, 'Excluir')
  await expect(row).toHaveCount(0)
  expect(errors).toEqual([])
})
