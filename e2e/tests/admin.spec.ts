import { expect, test, type Page } from '@playwright/test'
import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, E2E_PREFIX } from '../env'
import { confirmDialog, gql, png, registerReader, trackErrors, uniqueName } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required for admin tests')

async function signIn(page: Page, login: string, password: string) {
  await page.getByLabel('E-mail ou usuário').fill(login)
  await page.getByLabel('Senha').fill(password)
  await page.getByRole('button', { name: 'Entrar' }).click()
}

function files() {
  const dir = mkdtempSync(join(tmpdir(), 'mangytoons-e2e-'))
  const write = (name: string, data: Buffer | string) => {
    const path = join(dir, name)
    writeFileSync(path, data)
    return path
  }
  return {
    cover: write('capa.png', png(200, 300, [200, 60, 60])),
    pages: ['10.png', '2.png', '1.png'].map((n, i) => write(n, png(120, 180, [40 * i, 90, 160]))),
    text: write('nota.txt', 'not an image'),
  }
}

/** An empty (production) database has no genres: create one for the workflow. */
async function ensureGenre() {
  const { login } = await gql<{ login: { accessToken: string } }>(
    'mutation($l: String!, $p: String!) { login(input: { login: $l, password: $p }) { accessToken } }',
    { l: ADMIN_LOGIN, p: ADMIN_PASSWORD },
  )
  const { genres } = await gql<{ genres: { id: string }[] }>('{ genres { id } }', {}, login.accessToken)
  if (genres.length) return
  await gql(
    'mutation($n: String!) { createTerm(kind: GENRE, input: { name: $n }) { id } }',
    { n: uniqueName('genero-e2e-') },
    login.accessToken,
  )
}

test.describe('admin', () => {
  test.beforeAll(async () => {
    if (ADMIN_PASSWORD) await ensureGenre()
  })

  test('readers cannot enter the panel', async ({ page }) => {
    const reader = await registerReader()
    await page.goto(`${ADMIN_URL}/obras`)
    await expect(page).toHaveURL(/\/entrar/)
    await signIn(page, reader.login, reader.password)
    await expect(page.getByText('Esta conta não tem acesso ao painel.')).toBeVisible()
  })

  test('catalog workflow: create, upload, organize, publish, trash and restore', async ({ page }) => {
    const errors = trackErrors(page)
    const f = files()
    await page.goto(`${ADMIN_URL}/obras`)
    await signIn(page, ADMIN_LOGIN, ADMIN_PASSWORD)
    await expect(page).toHaveURL(`${ADMIN_URL}/obras`) // ?next= is honoured
    // list loaded (also on an empty production catalog)
    await expect(page.getByText(/\d+ obra\(s\)|Nenhuma obra encontrada\./)).toBeVisible()

    const title = uniqueName(`${E2E_PREFIX} `)
    await page.getByRole('link', { name: 'Nova obra' }).click()
    await page.getByLabel('Título *').fill(title)
    await page.getByLabel('Sinopse').fill('Obra fictícia criada pelo teste automatizado.')
    await page.getByLabel('Tipo').selectOption('MANHWA')
    await page.getByRole('combobox', { name: 'Gêneros' }).click()
    await page.getByRole('listbox', { name: 'Gêneros' }).getByRole('option').first().click()
    await expect(page.getByRole('list', { name: 'Gêneros selecionados' }).getByRole('listitem')).toHaveCount(1)
    await page.getByRole('button', { name: 'Criar rascunho' }).click()
    await expect(page.getByRole('heading', { name: title })).toBeVisible()

    // the cover is previewed and goes with the other changes
    await page.locator('input[type=file]').setInputFiles(f.cover)
    await expect(page.getByRole('img', { name: `Capa de ${title}` })).toBeVisible()
    await page.getByLabel('Sinopse').fill('Sinopse atualizada.')
    await page.getByRole('button', { name: 'Salvar alterações' }).click()
    await expect(page.getByText('Alterações salvas.')).toBeVisible()
    await expect(page.getByRole('region', { name: 'Salvar' })).toBeHidden()
    await expect(page.getByRole('img', { name: `Capa de ${title}` })).toHaveAttribute('src', /^https?:/)

    await page.getByRole('tab', { name: 'Volumes e capítulos' }).click()
    await page.getByLabel('Título do capítulo').fill('Começo')
    await page.getByRole('button', { name: 'Criar', exact: true }).click()
    await expect(page).toHaveURL(/capitulos\//)

    await page.locator('input[type=file]').setInputFiles([...f.pages, f.text])
    await expect(page.getByText('nota.txt: formato não suportado')).toBeVisible()
    await page.getByRole('button', { name: 'Enviar 3 página(s)' }).click()
    await expect(page.getByRole('heading', { name: 'Páginas (3)' })).toBeVisible()

    await page.getByRole('button', { name: 'Mover página 1 para frente' }).click()
    await page.getByRole('button', { name: 'Salvar ordem' }).click()
    await expect(page.getByText('Ordem das páginas salva.')).toBeVisible()

    await page.locator('.pages li').nth(2).getByRole('checkbox').check()
    await page.getByRole('button', { name: 'Remover 1 selecionada(s)' }).click()
    await confirmDialog(page, 'Remover')
    await expect(page.getByRole('heading', { name: 'Páginas (2)' })).toBeVisible()

    await page.getByRole('button', { name: 'Publicar' }).click()
    await confirmDialog(page, 'Publicar')
    await expect(page.locator('.head .badge', { hasText: 'Publicado' })).toBeVisible()

    await page.getByRole('navigation', { name: 'Trilha' }).getByRole('link', { name: title }).click()
    // exact: "Despublicar" also contains "publicar"
    await page.getByRole('button', { name: 'Publicar', exact: true }).click()
    await confirmDialog(page, 'Publicar')
    await expect(page.locator('.head .badge', { hasText: 'Publicada' })).toBeVisible()

    await page.getByRole('tab', { name: 'Histórico' }).click()
    await expect(page.getByText('work.published')).toBeVisible()

    await page.goto(`${ADMIN_URL}/obras`)
    await page.getByLabel('Buscar').fill(title)
    await expect(page.getByText('1 obra(s)')).toBeVisible()
    await page.getByLabel(`Selecionar ${title}`).check()
    await page.getByRole('button', { name: 'Mover para a lixeira' }).click()
    await confirmDialog(page, 'Mover para a lixeira')
    await expect(page.getByText('Mover para a lixeira: 1 concluída(s).')).toBeVisible()
    await page.getByRole('tab', { name: 'Lixeira' }).click()
    await page.getByLabel(`Selecionar ${title}`).check()
    await page.getByRole('button', { name: 'Restaurar' }).click()
    await confirmDialog(page, 'Restaurar')
    await expect(page.getByText('Restaurar: 1 concluída(s).')).toBeVisible()

    expect(errors).toEqual([])
  })

  test('people and governance: taxonomy, suspension, audit trail', async ({ page }) => {
    const errors = trackErrors(page)
    const reader = await registerReader()
    await page.goto(`${ADMIN_URL}/entrar`)
    await signIn(page, ADMIN_LOGIN, ADMIN_PASSWORD)
    await expect(page.getByText('Obras publicadas')).toBeVisible()

    const tag = uniqueName('tag-e2e-')
    await page.goto(`${ADMIN_URL}/taxonomias`)
    await page.getByRole('tab', { name: 'Tags' }).click()
    await page.getByRole('button', { name: 'Novo' }).click()
    await page.getByLabel('Nome *').fill(tag)
    await page.getByRole('button', { name: 'Salvar' }).click()
    await expect(page.getByRole('cell', { name: tag }).first()).toBeVisible()

    await page.goto(`${ADMIN_URL}/usuarios`)
    await page.getByLabel('Buscar').fill(reader.login)
    await page.getByRole('link', { name: reader.login }).click()
    await page.getByLabel('Nova situação').selectOption('SUSPENDED')
    await page.getByLabel('Motivo (registrado na auditoria)').fill('Teste automatizado')
    await page.getByRole('button', { name: 'Alterar situação' }).click()
    await confirmDialog(page, 'Alterar')
    await expect(page.locator('h1 + p .badge', { hasText: 'Suspensa' })).toBeVisible()

    await page.goto(`${ADMIN_URL}/auditoria`)
    await page.getByLabel('Entidade', { exact: true }).selectOption('user')
    await expect(page.getByText('user.status_changed').first()).toBeVisible()

    await page.getByRole('button', { name: /Conta de/ }).click()
    await page.getByRole('menuitem', { name: 'Sair' }).click()
    await expect(page).toHaveURL(/\/entrar/)
    expect(errors).toEqual([])
  })
})
