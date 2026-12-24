import { expect, test, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, READER_URL } from '../env'
import { apiToken, expectAccessible, gql, png, publishChapter, trackErrors, uniqueName } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required to open the panel')

const PHONE = { width: 320, height: 640 }
const fits = async (page: Page) => expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(PHONE.width)

async function signIn(page: Page, login: string, password: string) {
  await page.goto(`${ADMIN_URL}/entrar`)
  await page.getByLabel('E-mail ou usuário').fill(login)
  await page.getByLabel('Senha', { exact: true }).fill(password)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await page.waitForURL(u => !u.pathname.startsWith('/entrar'))
}

test('groups: created in the panel, credited in many chapters, shown to readers', async ({ page }) => {
  test.setTimeout(90_000)
  const errors = trackErrors(page)
  const token = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD!)
  const title = uniqueName('Creditada ')
  const { createWork: work } = await gql<{ createWork: { id: string, slug: string } }>(
    'mutation($t: String!) { createWork(input: { title: $t, type: MANGA }) { id slug } }', { t: title }, token)
  const chapters: string[] = []
  for (const n of [1, 2, 3]) chapters.push(await publishChapter(token, work.id, n))
  await gql('mutation($id: ID!) { publishWork(id: $id) { id } }', { id: work.id }, token)

  await page.setViewportSize(PHONE)
  await signIn(page, ADMIN_LOGIN, ADMIN_PASSWORD!)
  const name = uniqueName('Grupo ')
  await page.goto(`${ADMIN_URL}/grupos`)
  await page.getByRole('button', { name: 'Novo grupo' }).click()
  await expectAccessible(page, 'new group')
  await page.getByLabel('Nome do grupo').fill(name)
  await page.getByRole('button', { name: 'Criar grupo' }).click()
  await expect(page.getByRole('heading', { level: 1, name })).toBeVisible()

  // a wrong address is pointed out before it is sent
  await page.getByLabel('Descrição').fill('Traduzimos por gosto.')
  await page.getByRole('button', { name: 'Adicionar link' }).click()
  await page.getByLabel('Nome do link 1').fill('Discord')
  await page.getByLabel('Endereço do link 1').fill('discord.gg/lua')
  await page.getByRole('button', { name: 'Salvar', exact: true }).click()
  await expect(page.getByLabel('Endereço do link 1')).toBeFocused()
  await expect(page.getByText('Use um endereço completo')).toBeVisible()
  for (const theme of ['light', 'sepia', 'dark']) {
    await page.evaluate(t => document.documentElement.setAttribute('data-theme', t), theme)
    await expectAccessible(page, `group, ${theme}`)
  }
  await fits(page)
  await page.getByLabel('Endereço do link 1').fill('https://discord.gg/lua')
  await page.getByRole('button', { name: 'Salvar', exact: true }).click()
  await expect(page.getByText('Grupo salvo.')).toBeVisible()
  await page.locator('input[type=file]').setInputFiles({ name: 'logo.png', mimeType: 'image/png', buffer: png(400, 400, [90, 40, 160]) })
  await expect(page.getByRole('img', { name: `Imagem de ${name}` })).toBeVisible()

  // chapters 1 to 2 at once
  await page.goto(`${ADMIN_URL}/obras/${work.id}?aba=conteudo`)
  await expect(page.getByText('3 de 3 capítulo(s) sem crédito.')).toBeVisible()
  await page.getByRole('button', { name: 'Creditar capítulos' }).click()
  await page.getByLabel('Do capítulo', { exact: true }).fill('1')
  await page.getByLabel('Até o capítulo').fill('2')
  await expect(page.getByText('2 capítulo(s) escolhido(s)')).toBeVisible()
  await page.getByRole('combobox', { name: 'Grupos' }).fill(name)
  await page.getByRole('option', { name }).click()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog', { name: 'Creditar capítulos' })).toBeVisible()
  await expectAccessible(page, 'crediting')
  await page.getByRole('button', { name: 'Salvar créditos' }).click()
  await expect(page.getByText('1 de 3 capítulo(s) sem crédito.')).toBeVisible()
  await fits(page)

  // readers see it in the list and at the end of the chapter
  await page.goto(`${READER_URL}/obras/${work.slug}`)
  await expect(page.getByRole('link', { name: new RegExp(`Capítulo 1.*traduzido por ${name}`) }).first()).toBeVisible()
  await expect(page.getByText(name)).toHaveCount(2)
  await expectAccessible(page, 'work with credits')
  await fits(page)
  await page.goto(`${READER_URL}/ler/${chapters[0]}`)
  await expect(page.locator('.count')).toBeVisible()
  await page.keyboard.press('ArrowLeft') // right-to-left: left = next page
  await expect(page.getByText(`Traduzido por ${name}`)).toBeVisible()

  // suspended: the name goes, the chapters stay
  await page.goto(`${ADMIN_URL}/grupos`)
  await page.getByLabel('Buscar').fill(name)
  await page.getByRole('link', { name }).click()
  await page.getByRole('button', { name: 'Mudar a situação' }).click()
  await page.getByLabel('Suspenso').check()
  await page.getByLabel('Motivo').fill('Enviou sem autorização.')
  await expectAccessible(page, 'suspending')
  await page.getByRole('button', { name: 'Salvar situação' }).click()
  await expect(page.getByText('Motivo da situação atual')).toBeVisible()
  await page.goto(`${READER_URL}/obras/${work.slug}`)
  await expect(page.getByRole('link', { name: /Capítulo 1/ }).first()).toBeVisible()
  await expect(page.getByText(name)).toHaveCount(0)
  expect(errors).toEqual([])
})
