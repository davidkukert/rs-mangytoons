import { expect, test, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, E2E_PREFIX, READER_URL } from '../env'
import { apiToken, expectAccessible, gql, publishChapter, registerReader, trackErrors, uniqueName } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required to moderate')

async function signIn(page: Page, url: string, login: string, password: string) {
  await page.goto(`${url}/entrar`)
  await page.getByLabel('E-mail ou usuário').fill(login)
  await page.getByLabel('Senha', { exact: true }).fill(password)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await page.waitForURL(u => !u.pathname.startsWith('/entrar'))
}
const width = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth)

test('comments: conversation, report, banned word and moderation', async ({ page, browser }) => {
  test.slow()
  const errors = trackErrors(page)
  const editor = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  const title = uniqueName(`${E2E_PREFIX} `)
  const { createWork: work } = await gql<{ createWork: { id: string } }>('mutation($i: CreateWorkInput!) { createWork(input: $i) { id } }', { i: { title, type: 'MANGA' } }, editor)
  await gql('mutation($id: ID!) { publishWork(id: $id) { id } }', { id: work.id }, editor)
  const chapter = await publishChapter(editor, work.id, 1)
  const word = uniqueName('praga')
  // someone else's conversation
  const other = await registerReader()
  const token = await apiToken(other.login, other.password)
  const add = 'mutation($i: CommentInput!) { addComment(input: $i) { id } }'
  await gql(add, { i: { chapterId: chapter, body: 'O mestre era o vilão', spoiler: true } }, token)

  const reader = await registerReader()
  await page.setViewportSize({ width: 320, height: 640 })
  await signIn(page, READER_URL, reader.login, reader.password)
  await page.goto(`${READER_URL}/ler/${chapter}`)
  await expect(page.getByAltText('Página 1 de 1')).toBeVisible()
  await page.getByRole('button', { name: 'Ajustes' }).click()
  await page.getByRole('button', { name: 'Comentários (1)' }).click()
  const drawer = page.getByRole('dialog', { name: /^Comentários/ })
  const list = drawer.getByRole('list', { name: 'Comentários' })

  // a spoiler stays covered until asked for
  await expect(drawer.getByRole('button', { name: 'Mostrar spoiler' })).toBeVisible()
  await expect(drawer.getByText('O mestre era o vilão')).toHaveCount(0)
  await drawer.getByRole('button', { name: 'Mostrar spoiler' }).click()
  await expect(drawer.getByText('O mestre era o vilão')).toBeVisible()

  // write, edit and answer; markup is only text
  await drawer.getByRole('button', { name: 'Publicar' }).click()
  await expect(drawer.getByText('Escreva alguma coisa.')).toBeVisible()
  await drawer.getByRole('textbox', { name: 'Seu comentário' }).fill('Que <b>capítulo</b>! https://example.com')
  await drawer.getByRole('button', { name: 'Publicar' }).click()
  const mine = list.getByRole('listitem').filter({ hasText: 'Que <b>capítulo</b>! https://example.com' })
  await expect(mine).toBeVisible()
  await expect(mine.getByRole('link')).toHaveCount(0)
  await expect(page.getByRole('dialog', { name: 'Comentários (2)' })).toBeVisible()
  await mine.getByRole('button', { name: 'Editar seu comentário' }).click()
  await drawer.getByRole('textbox', { name: 'Editar comentário' }).fill(`Que ${word.toUpperCase()}!`)
  await drawer.getByRole('button', { name: 'Salvar' }).click()
  const edited = list.getByRole('listitem').filter({ hasText: `Que ${word.toUpperCase()}!` })
  await expect(edited.getByText('editado')).toBeVisible()
  const theirs = list.locator(':scope > li').filter({ hasText: 'O mestre era o vilão' })
  await theirs.getByRole('button', { name: 'Responder' }).click()
  await theirs.getByLabel(/^Responder a/).fill('Eu desconfiava')
  await theirs.locator('form').getByRole('button', { name: 'Responder' }).click()
  await expect(theirs.getByRole('list', { name: 'Respostas' }).getByText('Eu desconfiava')).toBeVisible()
  await expectAccessible(page, 'comments on a phone')
  expect(await width(page)).toBeLessThanOrEqual(320)

  // report the other one
  await theirs.getByRole('button', { name: /^Denunciar comentário de/ }).click()
  await theirs.getByLabel('Motivo').selectOption('Ofensa ou discurso de ódio')
  await expectAccessible(page, 'reporting a comment')
  await theirs.getByRole('button', { name: 'Denunciar', exact: true }).click()
  await expect(theirs.getByText('Denunciado')).toBeVisible()

  // the panel: a new banned word counts from now on
  const context = await browser.newContext({ viewport: { width: 320, height: 640 } })
  const panel = await context.newPage()
  const panelErrors = trackErrors(panel)
  await signIn(panel, ADMIN_URL, ADMIN_LOGIN, ADMIN_PASSWORD)
  await panel.goto(`${ADMIN_URL}/relatos?aba=regras`)
  await panel.getByLabel('Nova palavra ou expressão').fill(word)
  await panel.getByRole('button', { name: 'Adicionar' }).click()
  await expect(panel.getByRole('button', { name: `Remover ${word}` })).toBeVisible()
  await expectAccessible(panel, 'comment rules on a phone')
  expect(await width(panel)).toBeLessThanOrEqual(320)
  await drawer.getByRole('textbox', { name: 'Seu comentário' }).fill(`Mais uma ${word}`)
  await drawer.getByRole('button', { name: 'Publicar' }).click()
  await expect(list.getByText(`Mais uma ${word}`)).toBeVisible()

  await panel.getByRole('tab', { name: /^Comentários/ }).click()
  const cards = panel.getByRole('list', { name: 'Comentários para moderar' }).locator(':scope > li').filter({ hasText: title })
  await expect(cards).toHaveCount(2)
  const flagged = cards.filter({ hasText: 'Mais uma' })
  await expect(flagged.locator('mark')).toHaveText(word)
  await expectAccessible(panel, 'comment queue on a phone')
  expect(await width(panel)).toBeLessThanOrEqual(320)
  await panel.setViewportSize({ width: 1366, height: 768 })
  await expectAccessible(panel, 'comment queue')

  // keep, hide, suspend
  await flagged.getByRole('button', { name: 'Suspender pessoa' }).click()
  const dialog = panel.getByRole('dialog', { name: /^Suspender/ })
  await expectAccessible(panel, 'suspension dialog')
  await dialog.getByRole('button', { name: 'Suspender' }).click()
  await expect(flagged.getByText('Suspensa de comentar')).toBeVisible()
  await flagged.getByRole('button', { name: 'Ocultar' }).click()
  await expect(flagged).toHaveCount(0)
  await cards.getByRole('button', { name: 'Manter' }).click()
  await expect(cards).toHaveCount(0)
  await panel.getByLabel('Mostrar').selectOption('Ocultos')
  await expect(cards.filter({ hasText: 'Mais uma' }).getByRole('button', { name: 'Restaurar' })).toBeVisible()

  // the suspended reader still sees the hidden text, and only them
  await page.reload()
  await page.getByRole('button', { name: 'Ajustes' }).click()
  await page.getByRole('button', { name: /^Comentários \(/ }).click()
  await expect(drawer.getByText(/Você está sem comentar até/)).toBeVisible()
  await expect(drawer.getByText('Comentário oculto pela moderação.')).toBeVisible()
  await expectAccessible(page, 'suspended reader')
  const seen = await gql<{ comments: { nodes: { body: string | null }[] } }>('query($c: ID!) { comments(chapterId: $c) { nodes { body } } }', { c: chapter })
  expect(seen.comments.nodes.map(n => n.body)).toEqual([`Que ${word.toUpperCase()}!`, 'O mestre era o vilão'])

  // off in this work: nothing in the reader
  await panel.goto(`${ADMIN_URL}/obras/${work.id}`)
  await panel.getByRole('button', { name: 'Desligar comentários' }).click()
  await expect(panel.getByRole('button', { name: 'Ligar comentários' })).toBeVisible()
  await expectAccessible(panel, 'comments of a work')
  await page.reload()
  await page.getByRole('button', { name: 'Ajustes' }).click()
  await expect(page.getByRole('button', { name: 'Relatar problema neste capítulo' })).toBeVisible()
  await expect(page.getByRole('button', { name: /^Comentários/ })).toHaveCount(0)

  await gql('mutation($w: String!) { removeBannedWord(word: $w) { enabled } }', { w: word }, editor)
  expect(errors).toEqual([])
  expect(panelErrors).toEqual([])
  await context.close()
})
