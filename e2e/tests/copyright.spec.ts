import { expect, test, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, READER_URL } from '../env'
import { apiToken, expectAccessible, gql, inLastMail, publishChapter, trackErrors, uniqueName, useOwnAddress } from '../helpers'

// needs MAILER=file in the API
test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required to open the panel')

const PHONE = { width: 320, height: 640 }
const fits = async (page: Page) => expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(PHONE.width)

test('copyright: asking without an account, taking down, contesting and bringing back', async ({ page, browser }) => {
  test.setTimeout(90_000)
  const errors = trackErrors(page)
  const token = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD!)
  const title = uniqueName('Direitos ')
  const { createWork: work } = await gql<{ createWork: { id: string, slug: string } }>(
    'mutation($t: String!) { createWork(input: { title: $t, type: MANGA }) { id slug } }', { t: title }, token)
  await publishChapter(token, work.id, 1)
  await publishChapter(token, work.id, 2)
  await gql('mutation($id: ID!) { publishWork(id: $id) { id } }', { id: work.id }, token)

  // the request, from the page of the work
  await page.setViewportSize(PHONE)
  await useOwnAddress(page)
  await page.goto(`${READER_URL}/obras/${work.slug}`)
  await page.getByRole('link', { name: 'Denunciar uso sem autorização' }).click()
  await expect(page.getByLabel('Endereço da obra neste site')).toHaveValue(`/obras/${work.slug}`)
  await page.getByRole('button', { name: 'Enviar pedido' }).click()
  await expect(page.getByLabel('Seu nome ou o da empresa')).toBeFocused()
  await expect(page.getByText('Sem esta declaração')).toBeVisible()
  await expectAccessible(page, 'form with errors')
  await fits(page)
  const email = `${uniqueName('titular').replace(/\W/g, '')}@example.com`.toLowerCase()
  await page.getByLabel('Seu nome ou o da empresa').fill('Editora Exemplo')
  await page.getByLabel('Seu e-mail').fill(email)
  await page.getByLabel('Represento o titular').check()
  await page.getByLabel('Quem é o titular').fill('Autora Exemplo')
  await page.getByLabel('só sobre alguns capítulos').check()
  await page.getByLabel('Quais capítulos').fill('9')
  await page.getByLabel('A obra original e a prova').fill('Publicada em https://example.com/obra desde 2020.')
  await page.getByLabel('Declaro, sob as penas da lei').check()
  await page.getByRole('button', { name: 'Enviar pedido' }).click()
  await expect(page.getByText('Algum destes capítulos não existe')).toBeVisible()
  await page.getByLabel('Quais capítulos').fill('2')
  await page.getByRole('button', { name: 'Enviar pedido' }).click()
  await expect(page.getByRole('heading', { name: 'Confirme pelo seu e-mail' })).toBeVisible()

  // the link of the e-mail, in the other themes too
  const link = inLastMail(email, /\/direitos-autorais#\S+/)
  await page.goto('about:blank')
  await page.goto(`${READER_URL}${link}`)
  for (const theme of ['light', 'sepia', 'dark']) {
    await page.evaluate(t => document.documentElement.setAttribute('data-theme', t), theme)
    await expectAccessible(page, `confirming, ${theme}`)
  }
  await page.getByRole('button', { name: 'Confirmar pedido' }).click()
  await expect(page.getByRole('heading', { name: /Recebemos o pedido nº \d+/ })).toBeVisible()
  await fits(page)

  // the panel takes chapter 2 down
  const admin = await (await browser.newContext({ viewport: PHONE })).newPage()
  const adminErrors = trackErrors(admin)
  await admin.goto(`${ADMIN_URL}/entrar`)
  await admin.getByLabel('E-mail ou usuário').fill(ADMIN_LOGIN)
  await admin.getByLabel('Senha', { exact: true }).fill(ADMIN_PASSWORD!)
  await admin.getByRole('button', { name: 'Entrar' }).click()
  await admin.waitForURL(u => !u.pathname.startsWith('/entrar'))
  await admin.goto(`${ADMIN_URL}/direitos-autorais`)
  const claim = admin.getByRole('listitem').filter({ has: admin.getByRole('heading', { name: title }) })
  await expect(claim.getByText('Editora Exemplo, representa Autora Exemplo')).toBeVisible()
  await expectAccessible(admin, 'claims')
  await fits(admin)
  await claim.getByRole('button', { name: 'Tirar do ar' }).click()
  await expectAccessible(admin, 'taking down')
  await admin.getByRole('dialog').getByRole('button', { name: 'Tirar do ar' }).click()
  // while it is open, the list behind it is hidden
  await expect(admin.getByRole('dialog')).toHaveCount(0)
  await expect(claim).toHaveCount(0)
  expect(inLastMail(email, /Retiramos do ar .*capítulo 2/)).not.toBeNull()
  await page.goto(`${READER_URL}/obras/${work.slug}`)
  await expect(page.getByRole('link', { name: /Capítulo 1/ }).first()).toBeVisible()
  await expect(page.getByRole('link', { name: /Capítulo 2/ })).toHaveCount(0)

  // who published contests it on the page of the work
  await admin.goto(`${ADMIN_URL}/obras/${work.id}`)
  await expect(admin.getByText('Capítulo 2 fora do ar')).toBeVisible()
  await admin.getByRole('button', { name: /Contestar o pedido/ }).click()
  await admin.getByLabel('Por que o conteúdo pode ser publicado').fill('Temos contrato com a autora desde 2021.')
  await expectAccessible(admin, 'contesting')
  await admin.getByRole('button', { name: 'Enviar contestação' }).click()
  await expect(admin.getByText('Esperando a resposta')).toBeVisible()
  await expectAccessible(admin, 'work with a chapter down')
  await fits(admin)

  // and it comes back
  await admin.goto(`${ADMIN_URL}/direitos-autorais`)
  await expect(claim.getByText('Temos contrato com a autora')).toBeVisible()
  await claim.getByRole('button', { name: 'Pôr de volta no ar' }).click()
  await admin.getByLabel('Motivo').fill('O contrato apresentado é válido.')
  await admin.getByRole('dialog').getByRole('button', { name: 'Pôr de volta' }).click()
  // while it is open, the list behind it is hidden
  await expect(admin.getByRole('dialog')).toHaveCount(0)
  await expect(claim).toHaveCount(0)
  await page.reload()
  await expect(page.getByRole('link', { name: /Capítulo 2/ }).first()).toBeVisible()

  await gql('mutation($id: ID!) { deleteWork(id: $id) { id } }', { id: work.id }, token)
  await admin.context().close()
  expect([...errors, ...adminErrors]).toEqual([])
})
