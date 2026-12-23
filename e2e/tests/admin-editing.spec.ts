import { expect, test, type Page } from '@playwright/test'
import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, E2E_PREFIX } from '../env'
import { confirmDialog, expectAccessible, png, trackErrors, uniqueName } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required for admin tests')

async function signIn(page: Page, path: string) {
  await page.goto(`${ADMIN_URL}${path}`)
  await page.getByLabel('E-mail ou usuário').fill(ADMIN_LOGIN)
  await page.getByLabel('Senha').fill(ADMIN_PASSWORD)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await expect(page).toHaveURL(new RegExp(path.replace(/\//g, '\\/')))
}

function images(n: number) {
  const dir = mkdtempSync(join(tmpdir(), 'mangytoons-e2e-'))
  return Array.from({ length: n }, (_, i) => {
    const path = join(dir, `${String(i + 1).padStart(2, '0')}.png`)
    writeFileSync(path, png(120, 180, [30 + 60 * i, 90, 160]))
    return path
  })
}

test.describe('admin editing flows', () => {
  test('work form: sections, combobox with quick creation, save bar and leaving guard', async ({ page }) => {
    const errors = trackErrors(page)
    await signIn(page, '/obras/nova')
    const title = uniqueName(`${E2E_PREFIX} `)

    // sections and live preview
    await expect(page.getByRole('navigation', { name: 'Seções do formulário' }).getByRole('link')).toHaveText(['Informações', 'Classificação', 'Créditos', 'Capa', 'Link'])
    await page.getByLabel('Título *').fill(title)
    await expect(page.getByRole('region', { name: 'Como o leitor verá' })).toContainText(title)

    // combobox: filter, keyboard selection, removal with Backspace
    const genres = page.getByRole('combobox', { name: 'Gêneros' })
    await genres.click()
    await expect(genres).toHaveAttribute('aria-expanded', 'true')
    await genres.press('ArrowDown')
    await genres.press('Enter')
    const chosen = page.getByRole('list', { name: 'Gêneros selecionados' }).getByRole('listitem')
    await expect(chosen).toHaveCount(1)
    await genres.press('Backspace')
    await expect(chosen).toHaveCount(0)
    await genres.press('Enter')
    await expect(chosen).toHaveCount(1)
    await genres.press('Escape')
    await expect(genres).toHaveAttribute('aria-expanded', 'false')

    // quick creation of a tag
    const tag = uniqueName('tag-e2e-')
    const tags = page.getByRole('combobox', { name: 'Tags' })
    await tags.fill(tag)
    await page.getByRole('option', { name: `Criar tag “${tag}”` }).click()
    await expect(page.getByText(`“${tag}” criado.`)).toBeVisible()
    await expect(page.getByRole('list', { name: 'Tags selecionados' })).toContainText(tag)
    await expectAccessible(page, 'admin new work form')

    await page.getByRole('button', { name: 'Criar rascunho' }).click()
    await expect(page.getByRole('heading', { level: 1, name: title })).toBeVisible()
    // nothing changed yet: no save bar
    const saveBar = page.getByRole('region', { name: 'Salvar' })
    await expect(saveBar).toBeHidden()

    // change, discard
    await page.getByLabel('Sinopse').fill('Texto que será descartado.')
    await expect(saveBar).toContainText('Alterações não salvas')
    await saveBar.getByRole('button', { name: 'Descartar' }).click()
    await expect(page.getByLabel('Sinopse')).toHaveValue('')
    await expect(saveBar).toBeHidden()

    // how the link looks: made from the synopsis, or written
    const link = page.getByRole('group', { name: 'Prévia do link' })
    await expect(link).toContainText(`Leia ${title} no Mangytoons.`)
    await page.getByLabel('Descrição do link').fill('Uma frase para o Google.')
    await expect(link).toContainText('Uma frase para o Google.')
    await saveBar.getByRole('button', { name: 'Salvar alterações' }).click()
    await expect(page.getByText('Alterações salvas.')).toBeVisible()
    await page.reload()
    await expect(page.getByLabel('Descrição do link')).toHaveValue('Uma frase para o Google.')
    await expect(page.getByText('Alterações salvas.')).toHaveCount(0)

    // leaving with changes asks first
    await page.getByLabel('Sinopse').fill('Texto ainda não salvo.')
    await page.getByRole('navigation', { name: 'Seções do painel' }).getByRole('link', { name: 'Obras' }).click()
    const ask = page.getByRole('dialog', { name: 'Descartar alterações?' })
    await expect(ask).toBeVisible()
    await ask.getByRole('button', { name: 'Cancelar' }).click()
    await expect(page.getByLabel('Sinopse')).toHaveValue('Texto ainda não salvo.')
    await saveBar.getByRole('button', { name: 'Salvar alterações' }).click()
    await expect(page.getByText('Alterações salvas.')).toBeVisible()
    await page.getByRole('navigation', { name: 'Seções do painel' }).getByRole('link', { name: 'Obras' }).click()
    await expect(page.getByRole('heading', { level: 1, name: 'Obras' })).toBeVisible()
    expect(errors).toEqual([])
  })

  test('chapter editor: per-file upload, keyboard reordering, replace, preview and publish checks', async ({ page }) => {
    const errors = trackErrors(page)
    await signIn(page, '/obras/nova')
    const title = uniqueName(`${E2E_PREFIX} `)
    await page.getByLabel('Título *').fill(title)
    await page.getByRole('button', { name: 'Criar rascunho' }).click()
    await expect(page.getByRole('heading', { level: 1, name: title })).toBeVisible()
    await page.getByRole('tab', { name: 'Volumes e capítulos' }).click()
    await page.getByRole('button', { name: 'Criar', exact: true }).click()
    await expect(page).toHaveURL(/capitulos\//)

    // publishing waits for pages
    const publish = page.getByRole('button', { name: 'Publicar' })
    await expect(publish).toBeDisabled()
    await expect(page.locator('#checklist')).toContainText('Envie as páginas do capítulo')

    // upload with one row per file
    const files = images(3)
    await page.locator('input[type=file][multiple]').setInputFiles(files)
    const queue = page.getByRole('list', { name: 'Arquivos a enviar' }).getByRole('listitem')
    await expect(queue).toHaveCount(3)
    await expect(queue.first()).toContainText('na fila')
    await expect(page.locator('#checklist')).toContainText('Termine ou limpe os envios pendentes')
    await page.getByRole('button', { name: 'Enviar 3 página(s)' }).click()
    await expect(page.getByRole('heading', { name: 'Páginas (3)' })).toBeVisible()
    await expect(page.getByText('3 página(s) enviada(s).')).toBeVisible()

    // keyboard: pick up page 1, move it forward, drop; the moves are announced
    const live = page.locator('.page-grid [aria-live]')
    const first = page.getByRole('button', { name: 'Página 1 de 3' })
    const firstSrc = await first.locator('img').getAttribute('src')
    await first.focus()
    await page.keyboard.press('Space')
    await expect(live).toContainText('Página 1 pega')
    await page.keyboard.press('ArrowRight')
    await expect(live).toHaveText('Posição 2 de 3.')
    await page.keyboard.press('Space')
    await expect(live).toContainText('Página solta na posição 2 de 3')
    await expect(page.getByRole('button', { name: 'Página 2 de 3' }).locator('img')).toHaveAttribute('src', firstSrc!)
    await expect(publish).toBeDisabled()
    await expect(page.locator('#checklist')).toContainText('Salve (ou desfaça) a nova ordem')

    // Esc puts a held page back
    await page.getByRole('button', { name: 'Página 3 de 3' }).focus()
    await page.keyboard.press('Space')
    await page.keyboard.press('Home')
    await page.keyboard.press('Escape')
    await expect(live).toContainText('Movimento cancelado')
    await page.getByRole('button', { name: 'Salvar ordem' }).click()
    await expect(page.getByText('Ordem das páginas salva.')).toBeVisible()
    await expectAccessible(page, 'admin chapter editor')

    // replace page 2
    const replaced = await page.getByRole('button', { name: 'Página 2 de 3' }).locator('img').getAttribute('src')
    await page.getByLabel('Substituir página 2').setInputFiles(images(1))
    await expect(page.getByText('Página 2 substituída.')).toBeVisible()
    await expect(page.getByRole('heading', { name: 'Páginas (3)' })).toBeVisible()
    await expect(page.getByRole('button', { name: 'Página 2 de 3' }).locator('img')).not.toHaveAttribute('src', replaced!)

    // preview in the reader's vertical mode
    await page.getByRole('button', { name: 'Pré-visualizar' }).click()
    const preview = page.getByRole('dialog', { name: /Pré-visualização/ })
    await expect(preview.getByRole('img')).toHaveCount(3)
    await page.keyboard.press('Escape')

    // ready: only the note about the unpublished work remains
    await expect(page.locator('#checklist')).toContainText('A obra ainda não está publicada')
    await expect(publish).toBeEnabled()

    // schedule: past dates are refused; the draft shows when it goes live
    const badge = page.locator('.head .badge')
    await page.getByRole('button', { name: 'Agendar', exact: true }).click()
    const schedule = page.getByRole('dialog', { name: 'Agendar publicação' })
    await schedule.getByLabel('Data e hora').fill('2020-01-01T10:00')
    await schedule.getByRole('button', { name: 'Agendar', exact: true }).click()
    await expect(schedule).toContainText('Escolha uma data e hora no futuro.')
    await expectAccessible(page, 'admin schedule dialog')
    await schedule.getByLabel('Data e hora').fill('2099-01-05T09:30')
    await schedule.getByRole('button', { name: 'Agendar', exact: true }).click()
    await expect(schedule).toBeHidden()
    await expect(badge).toHaveText(/Agendado para 05\/01\/2099,? 09:30/)
    const chapterUrl = page.url()
    await page.goto(`${ADMIN_URL}/`)
    const upcoming = page.getByRole('region', { name: 'Próximas publicações' }).first()
    await expect(upcoming.getByRole('link', { name: title })).toBeVisible()
    await expectAccessible(page, 'admin dashboard with upcoming chapters')
    await page.goto(chapterUrl)
    await page.getByRole('button', { name: 'Cancelar agendamento' }).click()
    await confirmDialog(page, 'Cancelar agendamento')
    await expect(badge).toHaveText('Rascunho')

    await publish.click()
    await confirmDialog(page, 'Publicar')
    await expect(page.locator('.head .badge', { hasText: 'Publicado' })).toBeVisible()
    expect(errors).toEqual([])
  })
})
