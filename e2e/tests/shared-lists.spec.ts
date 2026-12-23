import { expect, test, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, E2E_PREFIX, READER_URL } from '../env'
import { apiToken, expectAccessible, gql, registerReader, trackErrors, uniqueName } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required to moderate')

async function signIn(page: Page, url: string, login: string, password: string) {
  await page.getByLabel('E-mail ou usuário').fill(login)
  await page.getByLabel('Senha', { exact: true }).fill(password)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await page.waitForURL(u => u.href.startsWith(url) && !u.pathname.startsWith('/entrar'))
}
const PHONE = { width: 320, height: 640 }
/** No text or button leaves the phone, also inside dialogs. */
async function fits(page: Page) {
  const wide = await page.evaluate(() => [...document.querySelectorAll('button, a, p, h1, h2, h3, li, input')]
    .filter(e => !e.closest('.sr-only, [aria-hidden="true"], [role="tablist"]') && e.getBoundingClientRect().right > innerWidth + 1).map(e => e.outerHTML.slice(0, 120)))
  expect(wide).toEqual([])
}

test('a list edited by a group, and its comments', async ({ page, browser }) => {
  test.slow()
  const errors = trackErrors(page)
  const editor = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  const titles = [uniqueName(`${E2E_PREFIX} `), uniqueName(`${E2E_PREFIX} `)]
  const works: string[] = []
  for (const title of titles) {
    const { createWork: w } = await gql<{ createWork: { id: string, slug: string } }>('mutation($i: CreateWorkInput!) { createWork(input: $i) { id slug } }', { i: { title, type: 'MANGA' } }, editor)
    await gql('mutation($id: ID!) { publishWork(id: $id) { id } }', { id: w.id }, editor)
    works.push(w.slug)
    if (works.length === 1) works[0] = w.id
  }
  const ana = await registerReader()
  const token = await apiToken(ana.login, ana.password)
  const name = uniqueName('Clube ')
  const { saveList: l } = await gql<{ saveList: { id: string } }>('mutation($t: String!) { saveList(title: $t) { id } }', { t: name }, token)
  await gql('mutation($l: ID!, $w: ID!) { setWorkInList(listId: $l, workId: $w, present: true) { id } }', { l: l.id, w: works[0] }, token)

  // Ana invites
  await page.setViewportSize(PHONE)
  await page.goto(`${READER_URL}/entrar?next=/listas/${l.id}`)
  await signIn(page, READER_URL, ana.login, ana.password)
  await page.getByRole('button', { name: 'Participantes' }).click()
  const people = page.getByRole('dialog', { name: 'Participantes' })
  await people.getByRole('button', { name: 'Criar link de convite' }).click()
  const link = await people.getByLabel('Link de convite').inputValue()
  expect(link).toContain('/convite#inv_')
  await expectAccessible(page, 'inviting to a list')
  await fits(page)
  await people.getByRole('button', { name: 'Fechar' }).first().click()

  // Bia comes by the link, signs in on the way and adds a work
  const bia = await registerReader()
  const context = await browser.newContext({ viewport: PHONE })
  const other = await context.newPage()
  const otherErrors = trackErrors(other)
  await other.goto(link.replace(new URL(link).origin, READER_URL))
  await expect(other.getByRole('heading', { level: 1, name })).toBeVisible()
  await expectAccessible(other, 'invitation')
  await fits(other)
  await other.getByRole('link', { name: 'Entrar para participar' }).click()
  await signIn(other, READER_URL, bia.login, bia.password)
  await other.getByRole('button', { name: 'Participar da lista' }).click()
  await expect(other).toHaveURL(`${READER_URL}/listas/${l.id}`)
  await expect(other.getByRole('button', { name: 'Editar' })).toHaveCount(0)
  await other.goto(`${READER_URL}/obras/${works[1]}`)
  await other.getByRole('button', { name: /lista/i }).first().click()
  await other.getByRole('dialog', { name: 'Adicionar a uma lista' }).getByRole('checkbox', { name: new RegExp(name) }).check()
  await expect(other.getByText(`Adicionada a ${name}.`)).toBeAttached()
  await expectAccessible(other, 'adding to a shared list')
  await fits(other)
  await other.goto(`${READER_URL}/biblioteca?aba=listas`)
  await other.getByRole('region', { name: 'Listas em grupo' }).getByRole('link', { name: new RegExp(name) }).click()
  await expect(other.getByRole('main').getByText(titles[1]!).first()).toBeVisible()
  await other.getByRole('button', { name: 'Organizar' }).click()
  await expect(other.getByRole('button', { name: `Remover ${titles[0]}` })).toBeVisible()
  await expectAccessible(other, 'organizing a shared list')
  await fits(other)

  // public: people talk about it
  await gql('mutation($l: ID!) { setListPublic(id: $l, public: true) { id } }', { l: l.id }, token)
  await other.reload()
  await other.getByRole('textbox', { name: 'Seu comentário' }).fill('Ótima seleção')
  await other.getByRole('button', { name: 'Publicar' }).click()
  await expect(other.getByRole('heading', { name: 'Comentários (1)' })).toBeVisible()
  await expectAccessible(other, 'comments of a list')
  await fits(other)
  await page.reload()
  const talk = page.getByRole('region', { name: /^Comentários/ })
  await talk.getByRole('button', { name: /^Responder/ }).click()
  await talk.getByRole('textbox', { name: /Resposta|Responder/ }).fill('Obrigada!')
  await talk.getByRole('button', { name: 'Responder', exact: true }).last().click()
  await expect(talk.getByText('Obrigada!')).toBeVisible()
  await other.goto(`${READER_URL}/notificacoes`)
  await other.getByRole('main').getByRole('link', { name: /respondeu ao seu comentário na lista/ }).click()
  await expect(other.getByText('Obrigada!')).toBeInViewport()

  // reported: the panel says it is on a list
  await talk.getByRole('button', { name: /^Denunciar/ }).first().click()
  await talk.getByRole('button', { name: /^(Enviar|Denunciar)/ }).last().click()
  await expect(page.getByText('Denúncia enviada', { exact: true })).toBeVisible()
  const team = await browser.newContext({ viewport: PHONE })
  const panel = await team.newPage()
  const panelErrors = trackErrors(panel)
  await panel.goto(`${ADMIN_URL}/entrar`)
  await signIn(panel, ADMIN_URL, ADMIN_LOGIN, ADMIN_PASSWORD)
  await panel.goto(`${ADMIN_URL}/relatos?aba=comentarios`)
  const card = panel.getByRole('list', { name: 'Comentários para moderar' }).locator(':scope > li').filter({ hasText: `Lista “${name}”` })
  // an empty page has no such button either
  await expect(card).toBeVisible()
  await expect(card.getByRole('button', { name: /comentários da obra/ })).toHaveCount(0)
  await expectAccessible(panel, 'comment of a list in the queue')
  await fits(panel)
  await card.getByRole('button', { name: 'Manter' }).click()
  await expect(card).toHaveCount(0)

  // Ana turns the comments off and takes Bia out
  await talk.getByRole('button', { name: 'Desligar comentários' }).click()
  await expect(talk.getByText('Desligados por você.')).toBeVisible()
  await expectAccessible(page, 'comments off in a list')
  await other.reload()
  await expect(other.getByRole('heading', { level: 1, name })).toBeVisible()
  await expect(other.getByRole('heading', { name: /^Comentários/ })).toHaveCount(0)
  await page.getByRole('button', { name: 'Participantes · 2' }).click()
  await expect(people.getByText(/Há um link que vale até/)).toBeVisible()
  await people.getByRole('button', { name: /^Remover/ }).click()
  await expect(people.getByRole('listitem')).toHaveCount(1)
  await people.getByRole('button', { name: 'Cancelar link' }).click()
  await expect(people.getByRole('button', { name: 'Criar link de convite' })).toBeVisible()
  await fits(page)
  await other.goto('about:blank')
  await other.goto(link.replace(new URL(link).origin, READER_URL))
  await expect(other.getByText('Este convite não vale mais').first()).toBeVisible()
  await expectAccessible(other, 'invitation not valid')

  expect([...errors, ...otherErrors, ...panelErrors]).toEqual([])
  await team.close()
  await context.close()
})
