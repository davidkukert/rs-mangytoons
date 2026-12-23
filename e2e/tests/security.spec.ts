import { expect, test, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, E2E_PREFIX, READER_URL } from '../env'
import { apiToken, authenticatorCode, confirmDialog, expectAccessible, gql, publishChapter, registerReader, steadyCode, trackErrors, uniqueName, useOwnAddress } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required for admin tests')

test.beforeEach(({ page }) => useOwnAddress(page))

async function fillSignIn(page: Page, base: string, login: string, password: string) {
  await page.goto(`${base}/entrar`)
  await page.getByLabel('E-mail ou usuário').fill(login)
  await page.getByLabel('Senha', { exact: true }).fill(password)
  await page.getByRole('main').getByRole('button', { name: 'Entrar' }).click()
}

async function expectFitsPhone(page: Page) {
  await page.setViewportSize({ width: 320, height: 700 })
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320)
  await page.setViewportSize({ width: 1280, height: 720 })
}

/** Turns the second step on in the open page; returns the key and the recovery codes. */
async function turnOn(page: Page, password: string) {
  const box = page.getByRole('region', { name: 'Verificação em duas etapas' })
  await box.getByRole('button', { name: 'Ligar as duas etapas' }).click()
  await box.getByLabel('Sua senha').fill('errada-123456')
  await box.getByRole('button', { name: 'Continuar' }).click()
  await expect(box.getByText('Senha incorreta.')).toBeVisible()
  await box.getByLabel('Sua senha').fill(password)
  await box.getByRole('button', { name: 'Continuar' }).click()
  await expect(box.getByRole('img', { name: /Código QR/ })).toBeVisible()
  await expectAccessible(page, 'second step: scanning')
  await expectFitsPhone(page)
  const key = await box.locator('.key code').innerText()
  await steadyCode()
  // the code before the current one is still good, and leaves the current one unused
  await box.getByLabel(/Código de 6 dígitos/).fill(authenticatorCode(key, -1))
  await box.getByRole('button', { name: 'Ligar', exact: true }).click()
  await expect(box.getByRole('heading', { name: 'Guarde seus códigos de recuperação' })).toBeFocused()
  const codes = await box.getByRole('listitem').allInnerTexts()
  expect(codes).toHaveLength(10)
  await expectAccessible(page, 'second step: recovery codes')
  await expectFitsPhone(page)
  await box.getByRole('button', { name: 'Já guardei' }).click()
  await expect(box.getByText('Restam 10 códigos de recuperação.')).toBeVisible()
  await expectFitsPhone(page)
  return { key, codes, box }
}

test('a reader signs in with two steps, and with a recovery code', async ({ page }) => {
  const errors = trackErrors(page)
  const { login, password } = await registerReader()
  await fillSignIn(page, READER_URL, login, password)
  await expect(page).not.toHaveURL(/\/entrar/)
  await page.goto(`${READER_URL}/perfil`)
  const { key, codes, box } = await turnOn(page, password)

  await page.evaluate(() => localStorage.clear())
  await fillSignIn(page, READER_URL, login, password)
  await expect(page.getByRole('heading', { level: 1, name: 'Verificação em duas etapas' })).toBeVisible()
  const field = page.getByLabel('Código', { exact: true })
  await expect(field).toBeFocused()
  await field.fill('12345')
  await page.getByRole('button', { name: 'Confirmar' }).click()
  await expect(page.getByText('Código incorreto ou já usado.')).toBeVisible()
  await expectAccessible(page, 'sign-in: second step')
  await steadyCode()
  await field.fill(authenticatorCode(key))
  await page.getByRole('button', { name: 'Confirmar' }).click()
  await expect(page).not.toHaveURL(/\/entrar/)

  // turned off with a recovery code
  await page.goto(`${READER_URL}/perfil`)
  await box.getByRole('button', { name: 'Desligar' }).click()
  await box.getByLabel('Sua senha').fill(password)
  await box.getByLabel(/ou de recuperação/).fill(codes[0]!.toLowerCase())
  await box.getByRole('button', { name: 'Desligar' }).click()
  await expect(box.getByRole('button', { name: 'Ligar as duas etapas' })).toBeVisible()
  expect(errors).toEqual([])
})

test('the panel asks its team for the second step', async ({ page }) => {
  const errors = trackErrors(page)
  const root = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  const admin = async () => {
    const person = await registerReader()
    const token = await apiToken(person.login, person.password)
    const { me } = await gql<{ me: { id: string } }>('{ me { id } }', {}, token)
    await gql('mutation($u: ID!) { assignRole(userId: $u, role: "admin") { id } }', { u: me.id }, root)
    return { ...person, id: me.id }
  }
  const [boss, other] = [await admin(), await admin()]

  await fillSignIn(page, ADMIN_URL, boss.login, boss.password)
  await expect(page).not.toHaveURL(/\/entrar/)
  await page.goto(`${ADMIN_URL}/seguranca`)
  await expect(page.getByText('Para exigir, ligue primeiro a sua')).toBeVisible()
  await expectAccessible(page, 'admin security')
  await page.getByRole('main').getByRole('link', { name: 'Minha conta' }).click()
  await turnOn(page, boss.password)
  const token = await page.evaluate(() => Object.values(localStorage).map((v) => {
    try {
      return (JSON.parse(v) as { accessToken?: string }).accessToken
    }
    catch {
      return undefined
    }
  }).find(Boolean))
  try {
    await page.goto(`${ADMIN_URL}/seguranca`)
    await page.getByRole('button', { name: 'Exigir da equipe' }).click()
    await confirmDialog(page, 'Exigir')
    await expect(page.getByRole('heading', { name: /Duas etapas para a equipe/ })).toContainText('Exigida')

    // who hasn't it yet only gets to turn it on; then, the panel opens
    await page.evaluate(() => localStorage.clear())
    await fillSignIn(page, ADMIN_URL, other.login, other.password)
    await expect(page).toHaveURL(/\/minha-conta/)
    await expect(page.getByText('O painel agora só abre com a verificação em duas etapas.')).toBeVisible()
    await page.goto(`${ADMIN_URL}/obras`)
    await expect(page).toHaveURL(/\/minha-conta/)
    await turnOn(page, other.password)
    await expect(page.getByText('por isso, você não pode desligá-la')).toBeVisible()
    await page.goto(`${ADMIN_URL}/obras`)
    await expect(page.getByRole('heading', { level: 1, name: 'Obras' })).toBeVisible()
  }
  finally {
    await gql('mutation { setTwoFactorForStaff(enabled: false) { twoFactorForStaff } }', {}, token)
  }

  // someone lost the phone
  await page.goto(`${ADMIN_URL}/usuarios/${boss.id}`)
  await page.getByRole('button', { name: 'Desligar as duas etapas' }).click()
  await confirmDialog(page, 'Desligar')
  await expect(page.getByRole('button', { name: 'Desligar as duas etapas' })).toHaveCount(0)
  for (const { id } of [boss, other]) await gql('mutation($u: ID!) { removeRole(userId: $u, role: "admin") { id } }', { u: id }, root)
  expect(errors).toEqual([])
})

test('works for adults wait until someone answers for them', async ({ page }) => {
  const errors = trackErrors(page)
  const t = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  const { createWork: work } = await gql<{ createWork: { id: string, slug: string, title: string } }>(
    'mutation($t: String!) { createWork(input: { title: $t, type: MANGA, contentRating: MATURE }) { id slug title } }', { t: uniqueName(`${E2E_PREFIX} `) }, t)
  await publishChapter(t, work.id, 1)
  try {
    await fillSignIn(page, ADMIN_URL, ADMIN_LOGIN, ADMIN_PASSWORD)
    await expect(page).not.toHaveURL(/\/entrar/)
    await page.goto(`${ADMIN_URL}/obras/${work.id}`)
    await expect(page.getByText('Só vai ao ar enquanto as obras adultas estiverem liberadas')).toBeVisible()
    await page.getByRole('button', { name: 'Publicar', exact: true }).first().click()
    await confirmDialog(page, 'Publicar')
    await expect(page.getByText('As obras adultas estão desativadas.').first()).toBeVisible()

    await page.goto(`${ADMIN_URL}/seguranca`)
    const box = page.getByRole('region', { name: /Obras adultas/ })
    await expect(box.getByRole('button', { name: 'Liberar obras adultas' })).toBeDisabled()
    await box.getByRole('checkbox').check()
    await box.getByRole('button', { name: 'Liberar obras adultas' }).click()
    await expect(box.getByText('Liberadas')).toBeVisible()
    await gql('mutation($id: ID!) { publishWork(id: $id) { id } }', { id: work.id }, t)
    await page.goto(`${READER_URL}/obras/${work.slug}`)
    await expect(page.getByRole('heading', { level: 1, name: work.title })).toBeVisible()

    await page.goto(`${ADMIN_URL}/seguranca`)
    await box.getByRole('button', { name: 'Tirar do ar' }).click()
    await confirmDialog(page, 'Tirar do ar')
    await expect(box.getByText(/fora do ar\.$/)).toBeVisible()
    await expectAccessible(page, 'admin security, adult works off')
    await expectFitsPhone(page)
    await page.goto(`${ADMIN_URL}/obras/${work.id}`)
    await expect(page.getByText('Fora do ar', { exact: true }).first()).toBeVisible()
    await page.goto(`${READER_URL}/obras/${work.slug}`)
    await expect(page.getByRole('heading', { level: 1, name: work.title })).toHaveCount(0)
  }
  finally {
    await gql('mutation { setAdultWorks(enabled: false) { adultWorks } }', {}, t)
    await gql('mutation($id: ID!) { deleteWork(id: $id) { id } }', { id: work.id }, t)
  }
  expect(errors).toEqual([])
})
