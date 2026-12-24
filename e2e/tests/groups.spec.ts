import { expect, test, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, READER_URL } from '../env'
import { apiToken, expectAccessible, gql, png, publishChapter, registerReader, trackErrors, uniqueName } from '../helpers'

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

test('groups: someone is invited, accepts, and works only on what is theirs', async ({ page, browser }) => {
  test.setTimeout(120_000)
  const errors = trackErrors(page)
  const token = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD!)
  const title = uniqueName('Do grupo ')
  const { createWork: work } = await gql<{ createWork: { id: string } }>(
    'mutation($t: String!) { createWork(input: { title: $t, type: MANGA }) { id } }', { t: title }, token)
  await publishChapter(token, work.id, 2)
  await gql('mutation($id: ID!) { publishWork(id: $id) { id } }', { id: work.id }, token)
  const name = uniqueName('Equipe ')
  const { saveGroup: group } = await gql<{ saveGroup: { id: string } }>('mutation($n: String!) { saveGroup(input: { name: $n }) { id } }', { n: name }, token)
  const reader = await registerReader()

  // the team of the site chooses the work and invites
  await page.setViewportSize(PHONE)
  await signIn(page, ADMIN_LOGIN, ADMIN_PASSWORD!)
  await page.goto(`${ADMIN_URL}/grupos/${group.id}`)
  await page.getByRole('button', { name: 'Liberar obras' }).click()
  await page.getByLabel('Adicionar obra').fill(title)
  await page.getByRole('button', { name: `Adicionar ${title}` }).click()
  await expectAccessible(page, 'choosing works')
  await page.getByRole('button', { name: 'Liberar', exact: true }).click()
  await expect(page.getByRole('link', { name: title })).toBeVisible()
  await page.getByLabel('Convidar pelo nome de usuário').fill(reader.login)
  await page.getByRole('button', { name: 'Convidar' }).click()
  await expect(page.getByText('Convite enviado', { exact: true })).toBeVisible()
  await expectAccessible(page, 'group with team')
  await fits(page)

  // the person can't open the panel before accepting
  const person = await (await browser.newContext({ viewport: PHONE })).newPage()
  const personErrors = trackErrors(person)
  await person.goto(`${ADMIN_URL}/entrar`)
  await person.getByLabel('E-mail ou usuário').fill(reader.login)
  await person.getByLabel('Senha', { exact: true }).fill(reader.password)
  await person.getByRole('button', { name: 'Entrar' }).click()
  await expect(person.getByText('Esta conta não tem acesso ao painel.')).toBeVisible()
  await person.goto(`${READER_URL}/entrar`)
  await person.getByLabel('E-mail ou usuário').fill(reader.login)
  await person.getByLabel('Senha', { exact: true }).fill(reader.password)
  await person.getByRole('button', { name: 'Entrar', exact: true }).click()
  await person.waitForURL(u => !u.pathname.startsWith('/entrar'))
  await person.goto(`${READER_URL}/notificacoes`)
  await person.getByRole('link', { name: new RegExp(name) }).click()
  await expect(person.getByRole('heading', { name: 'Grupos de tradução' })).toBeInViewport()
  for (const theme of ['light', 'sepia', 'dark']) {
    await person.evaluate(t => document.documentElement.setAttribute('data-theme', t), theme)
    await expectAccessible(person, `invitation, ${theme}`)
  }
  await person.getByRole('button', { name: `Aceitar o convite de ${name}` }).click()
  await expect(person.getByText('Você é membro.')).toBeVisible()
  await fits(person)

  // in the panel, only the group: one work, a draft of its own
  await signIn(person, reader.login, reader.password)
  await expect(person.getByRole('heading', { level: 1, name })).toBeVisible()
  await expect(person.getByRole('tab', { name: 'Página' })).toHaveCount(0)
  await person.getByRole('link', { name: title }).click()
  await person.getByLabel('Número').fill('1')
  await expectAccessible(person, 'work of the group')
  await fits(person)
  await person.getByRole('button', { name: 'Criar' }).click()
  await expect(person.getByRole('heading', { level: 1, name: 'Capítulo 1' })).toBeVisible()
  await person.locator('input[type=file]').first().setInputFiles({ name: '1.png', mimeType: 'image/png', buffer: png(400, 600, [90, 40, 160]) })
  await person.getByRole('button', { name: /^Enviar/ }).click()
  await expect(person.getByRole('heading', { name: 'Páginas (1)' })).toBeVisible()
  await expect(person.getByRole('button', { name: 'Publicar' })).toHaveCount(0)
  await expectAccessible(person, 'chapter of the group')
  await fits(person)
  await person.goto(`${ADMIN_URL}/obras/${work.id}`)
  await expect(person.getByRole('heading', { name: 'Sem acesso' })).toBeVisible()

  // removed: the panel closes at once
  await page.reload()
  await page.getByRole('button', { name: /^Remover Leitora/ }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Remover' }).click()
  await expect(page.getByText('Pessoa removida.')).toBeVisible()
  await person.goto(`${ADMIN_URL}/meu-grupo`)
  await expect(person.getByRole('heading', { name: 'Sem acesso' })).toBeVisible()
  expect([...errors, ...personErrors]).toEqual([])
})
