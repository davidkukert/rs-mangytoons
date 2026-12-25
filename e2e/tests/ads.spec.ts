import { readFile } from 'node:fs/promises'
import { expect, test, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, API_URL, E2E_PREFIX, READER_URL } from '../env'
import { apiToken, confirmDialog, expectAccessible, gql, png, publishChapter, registerReader, trackErrors, uniqueName } from '../helpers'

test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required for admin tests')

async function signIn(page: Page, path: string) {
  await page.goto(`${ADMIN_URL}${path}`)
  await page.getByLabel('E-mail ou usuário').fill(ADMIN_LOGIN)
  await page.getByLabel('Senha').fill(ADMIN_PASSWORD)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await expect(page).toHaveURL(new RegExp(`${path}$`))
}

const file = (w: number, h: number) => ({ name: `${w}x${h}.png`, mimeType: 'image/png', buffer: png(w, h, [20, 90, 158]) })

let wasOn = false
test.beforeAll(async () => {
  const t = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  wasOn = (await gql<{ adsEnabled: boolean }>('{ adsEnabled }', {}, t)).adsEnabled
  await gql('mutation { setAdsEnabled(enabled: true) }', {}, t)
})
async function forgetAds() {
  const t = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  const { ads } = await gql<{ ads: { id: string, advertiser: string }[] }>('{ ads { id advertiser } }', {}, t)
  for (const a of ads.filter(a => a.advertiser.startsWith(E2E_PREFIX))) await gql('mutation($id: ID!) { deleteAd(id: $id) }', { id: a.id }, t)
}
test.afterEach(forgetAds)
test.afterAll(async () => {
  const t = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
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
  await desktop.setInputFiles(file(300, 300))
  await expect(dialog.getByText(/A imagem tem 300 × 300 px/)).toBeVisible()
  await desktop.setInputFiles(file(970, 250))
  await dialog.getByLabel('Escolher a imagem para celular').setInputFiles(file(320, 100))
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

/** An ad in every place, saved as the panel does (multipart). */
async function createAd(page: Page, token: string, input: Record<string, unknown>) {
  const [wide, phone] = [file(970, 250), file(320, 100)]
  const operations = {
    query: 'mutation($i: AdInput!) { saveAd(input: $i) { id } }',
    variables: { i: { category: 'BOOKS', confirmsAllowed: true, weight: 10, positions: ['HOME', 'CATALOG', 'WORK', 'CHAPTER_END'], ...input, image: null, mobileImage: null } },
  }
  const r = await page.request.post(API_URL, {
    headers: { authorization: `Bearer ${token}` },
    multipart: { operations: JSON.stringify(operations), map: JSON.stringify({ 0: ['variables.i.image'], 1: ['variables.i.mobileImage'] }), 0: wide, 1: phone },
  })
  const body = await r.json() as { data: { saveAd: { id: string } } | null }
  expect(body.data, JSON.stringify(body)).toBeTruthy()
  return body.data!.saveAd.id
}

test('readers see ads where they are allowed, without the page moving, and subscribers none', async ({ page }) => {
  const errors = trackErrors(page)
  const t = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  const { createWork: work } = await gql<{ createWork: { id: string, slug: string } }>(
    'mutation($t: String!) { createWork(input: { title: $t, type: MANGA }) { id slug } }', { t: uniqueName(`${E2E_PREFIX} `) }, t)
  const chapter = await publishChapter(t, work.id, 1)
  await gql('mutation($id: ID!) { publishWork(id: $id) { id } }', { id: work.id }, t)
  // others would take turns with it
  const { ads } = await gql<{ ads: { id: string, isPaused: boolean }[] }>('{ ads { id isPaused } }', {}, t)
  const pause = (id: string, p: boolean) => gql('mutation($id: ID!, $p: Boolean!) { setAdPaused(id: $id, paused: $p) { id } }', { id, p }, t)
  const others = ads.filter(a => !a.isPaused)
  for (const a of others) await pause(a.id, true)
  const alt = 'Livros da semana'
  const id = await createAd(page, t, { advertiser: uniqueName(`${E2E_PREFIX} leitor `), altText: alt, linkUrl: '/colecoes' })

  const ad = page.getByRole('complementary', { name: 'Publicidade' })
  try {
    for (const [path, name] of [['/', 'home'], ['/catalogo', 'catalog'], [`/obras/${work.slug}`, 'work']] as const) {
      await page.goto(`${READER_URL}${path}`)
      await expect(ad.getByRole('img', { name: alt }), name).toBeVisible()
      await expect(ad).toContainText('Publicidade')
      await ad.scrollIntoViewIfNeeded()
      await expectAccessible(page, `${name} with an ad`)
    }

    // the room is there before the image
    await page.route(/\/ads\//, async (r) => {
      await new Promise(done => setTimeout(done, 800))
      await r.continue()
    })
    await page.goto(`${READER_URL}/catalogo`)
    await expect(ad).toBeVisible()
    const before = await ad.boundingBox()
    const image = ad.getByRole('img', { name: alt })
    await expect.poll(() => image.evaluate((i: HTMLImageElement) => i.complete && i.naturalWidth)).toBe(970)
    expect(await ad.boundingBox()).toEqual(before)
    await page.unrouteAll({ behavior: 'wait' })

    // phones get their own image, and nothing overflows
    await page.setViewportSize({ width: 320, height: 640 })
    await page.goto(`${READER_URL}/`)
    await expect.poll(() => image.evaluate((i: HTMLImageElement) => i.naturalWidth)).toBe(320)
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320)

    // only after the chapter ends, never between the pages
    await page.goto(`${READER_URL}/ler/${chapter}`)
    await expect(page.locator('[data-page="1"] img')).toBeVisible()
    const end = page.getByRole('region', { name: /^Fim de/ })
    await expect(ad).toHaveCount(0)
    // read from right to left
    await page.keyboard.press('ArrowLeft')
    await expect(end.getByRole('img', { name: alt })).toBeVisible()
    await expect(ad).toHaveCount(1)
    await expectAccessible(page, 'chapter end with an ad')

    // seen and clicked: only sums
    const sums = async () => (await gql<{ adDays: { position: string, views: number, clicks: number }[] }>('query($id: ID!) { adDays(id: $id) { position views clicks } }', { id }, t)).adDays
    await expect.poll(async () => (await sums()).find(d => d.position === 'CHAPTER_END')?.views).toBe(1)
    await end.getByRole('link', { name: alt }).click()
    await expect(page).toHaveURL(`${READER_URL}/colecoes`)
    await expect.poll(async () => (await sums()).find(d => d.position === 'CHAPTER_END')?.clicks).toBe(1)

    // with a subscription, given by the team too, there are none
    const reader = await registerReader()
    await gql('mutation($u: String!) { grantCourtesy(username: $u, days: 30, note: "") }', { u: reader.login }, t)
    await page.goto(`${READER_URL}/entrar`)
    await page.getByLabel('E-mail ou usuário').fill(reader.login)
    await page.getByLabel('Senha', { exact: true }).fill(reader.password)
    await page.getByRole('button', { name: 'Entrar' }).click()
    await page.waitForURL(u => !u.pathname.startsWith('/entrar'))
    await page.goto(`${READER_URL}/catalogo`)
    await expect(page.getByText(/obras? encontradas?/)).toBeVisible()
    await expect(ad).toHaveCount(0)
  }
  finally {
    for (const a of others) await pause(a.id, false)
    await gql('mutation($id: ID!) { deleteWork(id: $id) { id } }', { id: work.id }, t)
  }

  // what the advertiser gets
  await page.setViewportSize({ width: 1280, height: 800 })
  await signIn(page, '/anuncios')
  await page.getByRole('row').filter({ hasText: 'leitor' }).getByRole('button', { name: 'Resultados' }).click()
  const results = page.getByRole('dialog', { name: /^Resultados/ })
  await expect(results.getByRole('row', { name: /^Fim do capítulo/ })).toHaveText(/1\s*1$/)
  await expectAccessible(page, 'ad results')
  const [saved] = await Promise.all([page.waitForEvent('download'), results.getByRole('button', { name: 'Baixar CSV' }).click()])
  const csv = await readFile(await saved.path(), 'utf8')
  expect(csv).toContain('Dia;Lugar;Exibições;Cliques')
  expect(csv).toMatch(/;Fim do capítulo;1;1\r\n/)
  expect(errors).toEqual([])
})

test('the network loads only for who accepts, and never on the other pages', async ({ page }) => {
  const errors = trackErrors(page)
  const t = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  type Network = { enabled: boolean, client: string | null, places: { position: string, source: string, slot: string | null }[] }
  const before = (await gql<{ adNetwork: Network }>('{ adNetwork { enabled client places { position source slot } } }', {}, t)).adNetwork
  const save = (i: Network) => gql('mutation($i: AdNetworkInput!) { saveAdNetwork(input: $i) { enabled } }', { i }, t)
  // a made-up network: it fills the first ad, and has nothing for the next ones
  const asked: string[] = []
  await page.route('https://pagead2.googlesyndication.com/**', async (r) => {
    asked.push(r.request().url())
    await r.fulfill({
      contentType: 'text/javascript',
      headers: { 'access-control-allow-origin': '*' },
      body: `(() => {
        const queue = window.adsbygoogle; window.personal = queue.requestNonPersonalizedAds; let n = 0
        const fill = () => { const i = document.querySelector('ins.adsbygoogle:not([data-ad-status])'); if (!i) return
          if (n++) return i.setAttribute('data-ad-status', 'unfilled')
          i.textContent = 'anúncio da rede ' + i.dataset.adSlot; i.setAttribute('data-ad-status', 'filled') }
        queue.forEach(fill); window.adsbygoogle = { push: fill } })()`,
    })
  })
  const ad = page.getByRole('complementary', { name: 'Publicidade' })
  const ask = page.getByRole('region', { name: 'Anúncios do Google' })
  const code = () => page.evaluate(() => 'personal' in window)
  try {
    await createAd(page, t, { advertiser: uniqueName(`${E2E_PREFIX} `), altText: 'No lugar da rede', linkUrl: '/colecoes', positions: ['CATALOG'] })
    // set up in the panel
    await save({ enabled: false, client: null, places: [] })
    await signIn(page, '/anuncios')
    const panel = page.getByRole('region', { name: /^Rede do Google/ })
    await panel.getByLabel('Usar a rede do Google').check()
    await panel.getByRole('button', { name: 'Salvar rede' }).click()
    await expect(panel.getByText('Use ca-pub- e 16 números')).toBeVisible()
    await panel.getByLabel('Código da conta').fill('ca-pub-1234567890123456')
    for (const [name, unit] of [['Início', '1111111111'], ['Catálogo', '2222222222']] as const) {
      const place = panel.getByRole('group', { name })
      await place.getByLabel('O que aparece').selectOption('NETWORK')
      await place.getByLabel('Bloco de anúncios').fill(unit)
    }
    await expectAccessible(page, 'ad network')
    await panel.getByRole('button', { name: 'Salvar rede' }).click()
    await confirmDialog(page, 'Ligar')
    await expect(panel.getByText('Ligada', { exact: true })).toBeVisible()

    // nothing before the answer, nor after a no
    await page.goto(`${READER_URL}/`)
    await expect(ask).toBeVisible()
    await expectAccessible(page, 'ad consent')
    await page.setViewportSize({ width: 320, height: 640 })
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320)
    await page.setViewportSize({ width: 1280, height: 800 })
    await ask.getByRole('button', { name: 'Recusar' }).click()
    await expect(ask).toHaveCount(0)
    await page.goto(`${READER_URL}/catalogo`)
    await expect(page.getByText(/obras? encontradas?/)).toBeVisible()
    await expect(ask).toHaveCount(0)
    expect(asked).toEqual([])

    // changing one's mind, from the footer
    await page.goto(`${READER_URL}/`)
    await page.getByRole('button', { name: 'Preferências de anúncios' }).click()
    await expect(ask).toBeFocused()
    await ask.getByRole('button', { name: 'Aceitar' }).click()
    await expect(ad).toContainText('anúncio da rede 1111111111')
    expect(await page.evaluate(() => (window as unknown as { personal: number }).personal)).toBe(1)
    expect(await ad.locator('ins').getAttribute('data-tag-for-age-treatment')).toBe('2')

    // with nothing to show: the own ad, or its room stays empty
    await page.getByRole('banner').getByRole('link', { name: 'Catálogo' }).click()
    await expect(ad.getByRole('img', { name: 'No lugar da rede' })).toBeVisible()
    await page.getByRole('banner').getByRole('link', { name: 'Início', exact: true }).click()
    await expect(page.locator('ins[data-ad-status="unfilled"]')).toHaveCount(1)
    await expect(ad).toHaveCount(0)
    expect(asked).toHaveLength(1)

    // signing in opens anew, without its code
    expect(await code()).toBe(true)
    await page.getByRole('banner').getByRole('link', { name: 'Entrar' }).click()
    await expect(page.getByLabel('E-mail ou usuário')).toBeVisible()
    expect(await code()).toBe(false)

    // taking it back removes the code at once
    await page.goto(`${READER_URL}/`)
    await expect(ad).toContainText('anúncio da rede')
    await page.getByRole('button', { name: 'Preferências de anúncios' }).click()
    await Promise.all([page.waitForEvent('load'), ask.getByRole('button', { name: 'Recusar' }).click()])
    await expect(page.getByRole('heading', { name: 'Novos capítulos' })).toBeVisible()
    expect(await code()).toBe(false)
  }
  finally {
    await save(before)
  }
  expect(errors).toEqual([])
})

test('a banner of A-ADS stays in its frame, for adults who accept', async ({ page }) => {
  const errors = trackErrors(page)
  const t = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  const fields = 'site app unit places { position source phoneTall }'
  const { aads: before } = await gql<{ aads: Record<string, unknown> }>(`{ aads { ${fields} } }`, {}, t)
  const save = (i: unknown) => gql(`mutation($i: AadsInput!) { saveAads(input: $i) { ${fields} } }`, { i }, t)
  const asked: (string | undefined)[] = []
  // a page of theirs that tries to leave its frame
  await page.context().route('https://acceptable.a-ads.com/**', (r) => {
    asked.push(r.request().headers().referer)
    return r.fulfill({ contentType: 'text/html', body: `<!doctype html><body style="margin:0"><script>
      const tries = []
      try { tries.push(top.localStorage.length) } catch { tries.push('no storage') }
      try { top.location.href = 'https://example.com/' } catch { tries.push('no navigation') }
      document.body.insertAdjacentHTML('beforeend', '<p id=ad>banner ' + location.pathname + location.search + ' ' + tries.join(', ') + '</p>')</script>` })
  })
  const { createWork: work } = await gql<{ createWork: { id: string, slug: string } }>(
    'mutation($t: String!) { createWork(input: { title: $t, type: MANGA }) { id slug } }', { t: uniqueName(`${E2E_PREFIX} `) }, t)
  const chapter = await publishChapter(t, work.id, 1)
  await gql('mutation($id: ID!) { publishWork(id: $id) { id } }', { id: work.id }, t)
  const ad = page.getByRole('complementary', { name: 'Publicidade' })
  const frame = page.locator('iframe[title="Anúncio"]')
  const inside = page.frameLocator('iframe[title="Anúncio"]').locator('#ad')
  const ask = page.getByRole('region', { name: 'Anúncios da A-ADS' })
  try {
    await save({ site: false, app: false, unit: null, places: [] })
    await signIn(page, '/anuncios')
    const panel = page.getByRole('region', { name: /^A-ADS/ })
    for (const name of ['Início', 'Fim do capítulo']) await panel.getByRole('group', { name }).getByLabel('O que aparece').selectOption('NETWORK')
    await panel.getByRole('group', { name: 'Fim do capítulo' }).getByLabel('Tamanho no celular').selectOption({ label: '300 × 250' })
    await panel.getByLabel('Usar no site').check()
    await panel.getByRole('button', { name: 'Salvar A-ADS' }).click()
    await expect(panel.getByText('Cole o código do bloco, ou só o número dele.')).toBeVisible()
    await expectAccessible(page, 'a-ads')
    await panel.getByLabel('Bloco de anúncios').fill('<iframe data-aa="2448856" src="//acceptable.a-ads.com/2448856/?size=Adaptive"></iframe>')
    await page.setViewportSize({ width: 320, height: 700 })
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320)
    await page.setViewportSize({ width: 1280, height: 800 })
    await panel.getByRole('button', { name: 'Salvar A-ADS' }).click()
    await confirmDialog(page, 'Já bloqueei, ligar')
    await expect(panel.getByText('Só no site', { exact: true })).toBeVisible()

    // nothing before the answer, nor after a no
    await page.goto(`${READER_URL}/`)
    await expect(ask).toContainText('18 anos ou mais')
    await expectAccessible(page, 'a-ads consent')
    await ask.getByRole('button', { name: 'Recusar' }).click()
    await page.reload()
    await expect(page.getByRole('button', { name: 'Preferências de anúncios' })).toBeVisible()
    await expect(ask).toHaveCount(0)
    expect(asked).toEqual([])

    await page.getByRole('button', { name: 'Preferências de anúncios' }).click()
    await ask.getByRole('button', { name: 'Tenho 18 anos e aceito' }).click()
    await ad.scrollIntoViewIfNeeded()
    await expect(inside).toHaveText('banner /2448856/?size=728x90 no storage, no navigation')
    await expect(frame).toHaveAttribute('data-aa', '2448856')
    await expect(page).toHaveURL(`${READER_URL}/`)
    await expectAccessible(page, 'home with a banner')

    // whole in a small phone, over the margins, and the page doesn't get wider
    await page.setViewportSize({ width: 320, height: 640 })
    await page.reload()
    await ad.scrollIntoViewIfNeeded()
    await expect(inside).toContainText('size=320x50')
    expect(await frame.boundingBox()).toMatchObject({ x: 0, width: 320, height: 50 })
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320)

    // at the end of a chapter, never on the way
    await page.goto(`${READER_URL}/ler/${chapter}`)
    await expect(page.locator('[data-page="1"] img')).toBeVisible()
    await expect(ad).toHaveCount(0)
    await page.keyboard.press('ArrowLeft')
    await expect(inside).toContainText('size=300x250')
    // they learn the site, never what is being read
    expect(new Set(asked)).toEqual(new Set([`${READER_URL}/`]))
  }
  finally {
    await save(before)
  }
  expect(errors.filter(e => !/top|navigat|ERR_FAILED|frame/i.test(e))).toEqual([])
})
