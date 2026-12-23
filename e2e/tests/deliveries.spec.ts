import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { expect, test, type Page } from '@playwright/test'
import { ADMIN_LOGIN, ADMIN_PASSWORD, ADMIN_URL, READER_URL } from '../env'
import { expectAccessible, registerReader, trackErrors } from '../helpers'

// needs PUSH_PRIVATE_KEY and MAILER=file in the API
test.skip(!ADMIN_PASSWORD, 'E2E_ADMIN_PASSWORD (or SEED_ADMIN_PASSWORD) is required to open the panel')
test.use({ serviceWorkers: 'allow' })

const OUTBOX = process.env.E2E_MAIL_OUTBOX ?? join(import.meta.dirname, '../../.dev-mail')
const PHONE = { width: 320, height: 640 }
const width = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth)

async function signIn(page: Page, url: string, login: string, password: string) {
  await page.goto(`${url}/entrar`)
  await page.getByLabel('E-mail ou usuário').fill(login)
  await page.getByLabel('Senha', { exact: true }).fill(password)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await page.waitForURL(u => !u.pathname.startsWith('/entrar'))
}
/** The path of the link in the last message to the address. */
function mailedLink(to: string): string | null {
  if (!existsSync(OUTBOX)) return null // made with the first message
  const texts = readdirSync(OUTBOX).sort().map(f => readFileSync(join(OUTBOX, f), 'utf8')).filter(t => t.startsWith(`To: ${to}\n`))
  return texts.at(-1)?.match(/\/emails#\S+/)?.[0] ?? null
}

test('push and e-mail: choosing, confirming the address and following in the panel', async ({ page, context, browser }) => {
  const errors = trackErrors(page)
  await page.setViewportSize(PHONE)
  await context.grantPermissions(['notifications'], { origin: new URL(READER_URL).origin })
  // the push service is the only thing made up: the test browser has none
  await page.addInitScript(() => {
    const b64 = (b: ArrayBuffer) => btoa(String.fromCharCode(...new Uint8Array(b))).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '')
    let sub: unknown = null
    PushManager.prototype.getSubscription = async () => sub as PushSubscription | null
    PushManager.prototype.subscribe = async (o) => {
      const pair = await crypto.subtle.generateKey({ name: 'ECDH', namedCurve: 'P-256' }, true, ['deriveBits'])
      const keys = { p256dh: b64(await crypto.subtle.exportKey('raw', pair.publicKey)), auth: b64(crypto.getRandomValues(new Uint8Array(16)).buffer) }
      const endpoint = `https://fcm.googleapis.com/fcm/send/e2e-${crypto.randomUUID()}`
      sub = { options: o, toJSON: () => ({ endpoint, keys }), unsubscribe: async () => !(sub = null) }
      return sub as PushSubscription
    }
  })
  const reader = await registerReader()
  await signIn(page, READER_URL, reader.login, reader.password)
  await page.waitForFunction(async () => (await navigator.serviceWorker.ready).active?.state === 'activated')
  await page.goto(`${READER_URL}/perfil`)
  const region = page.getByRole('region', { name: 'Notificações' })
  const chapters = region.getByRole('group', { name: 'Capítulos novos do que leio ou favoritei' })
  await expect(chapters.getByLabel('Sino')).toBeChecked()
  await expect(chapters.getByLabel('Push')).not.toBeChecked()
  await expect(chapters.getByLabel('E-mail')).not.toBeChecked()

  // push: the first topic turns it on in this browser
  await chapters.getByLabel('Push').check()
  await expect(region.getByText('Este aparelho recebe os avisos por push.')).toBeVisible()
  await region.getByRole('button', { name: 'Desligar neste aparelho' }).click()
  await expect(region.getByText('Este aparelho ainda não recebe push.')).toBeVisible()
  await region.getByRole('button', { name: 'Ligar neste aparelho', exact: true }).click()
  await expect(region.getByRole('button', { name: 'Desligar neste aparelho' })).toBeVisible()

  // e-mail: only after the address is confirmed
  await chapters.getByLabel('E-mail').check()
  await expect(region.getByText(/Falta confirmar seu endereço/)).toBeVisible()
  await expectAccessible(page, 'notice settings')
  expect(await width(page)).toBeLessThanOrEqual(320)
  const email = await region.locator('strong').innerText()
  await expect.poll(() => mailedLink(email)).toContain('#confirmar=mail_')
  const link = mailedLink(email)!
  const guest = await browser.newContext({ viewport: PHONE })
  const mail = await guest.newPage()
  await mail.goto(READER_URL + link)
  await expect(mail.getByRole('heading', { level: 1, name: 'Confirmar e-mail' })).toBeVisible()
  await expectAccessible(mail, 'confirming the address')
  await mail.getByRole('button', { name: 'Confirmar' }).click()
  await expect(mail.getByRole('heading', { level: 1, name: 'E-mail confirmado' })).toBeVisible()
  await page.reload()
  await expect(chapters.getByLabel('E-mail')).toBeChecked()
  await expect(region.getByText(/Falta confirmar/)).toHaveCount(0)
  // used already, and one that never was
  await mail.reload()
  await mail.getByRole('button', { name: 'Confirmar' }).click()
  await expect(mail.getByRole('heading', { level: 1, name: 'Este link não vale mais' })).toBeVisible()
  await mail.goto('about:blank')
  await mail.goto(`${READER_URL}/emails#sair=nada`)
  await expect(mail.getByRole('heading', { level: 1, name: 'Parar de receber e-mails' })).toBeVisible()
  await expectAccessible(mail, 'stopping the e-mails')
  expect(await width(mail)).toBeLessThanOrEqual(320)
  await mail.getByRole('button', { name: 'Parar de receber' }).click()
  await expect(mail.getByRole('heading', { level: 1, name: 'Este link não vale mais' })).toBeVisible()
  await guest.close()

  // the service worker shows what arrives and opens only pages of the site
  // (a browser without a window shows no notifications: what it is told counts)
  const worker = context.serviceWorkers().find(w => w.url().startsWith(new URL(READER_URL).origin))!
  const shown = await worker.evaluate(async () => {
    const sw = globalThis as unknown as {
      registration: { showNotification: unknown }
      clients: { matchAll: unknown, openWindow: unknown }
      dispatchEvent: (e: Event) => boolean
    }
    const calls: unknown[] = []
    sw.registration.showNotification = async (title: string, o: { body: string, data: { url: string } }) => void calls.push([title, o.body, o.data.url])
    sw.clients.matchAll = async () => []
    sw.clients.openWindow = async (url: string) => void calls.push(new URL(url).pathname)
    const Push = (globalThis as unknown as { PushEvent: new (t: string, o: { data: string }) => Event }).PushEvent
    sw.dispatchEvent(new Push('push', { data: JSON.stringify({ title: 'Obra', body: 'Capítulo 3 disponível', url: '/ler/x' }) }))
    for (const url of ['/ler/x', 'https://example.com/fora']) {
      sw.dispatchEvent(Object.assign(new Event('notificationclick'), { notification: { close: () => undefined, data: { url } }, waitUntil: () => undefined }))
    }
    await new Promise(r => setTimeout(r, 100))
    return calls
  })
  expect(shown).toEqual([['Obra', 'Capítulo 3 disponível', '/ler/x'], '/ler/x', '/'])

  // the panel
  const team = await browser.newContext({ viewport: PHONE })
  const panel = await team.newPage()
  const panelErrors = trackErrors(panel)
  await signIn(panel, ADMIN_URL, ADMIN_LOGIN, ADMIN_PASSWORD)
  await panel.goto(`${ADMIN_URL}/envios`)
  await expect(panel.getByRole('region', { name: /^Push/ }).getByText(/aparelhos? recebem?/)).toBeVisible()
  const mails = panel.getByRole('region', { name: /^E-mail diário/ })
  await mails.getByRole('button', { name: 'Enviar teste para mim' }).click()
  await expect(panel.getByText('Teste enviado para o seu e-mail.', { exact: true }).first()).toBeVisible()
  await expectAccessible(panel, 'deliveries')
  expect(await width(panel)).toBeLessThanOrEqual(320)
  expect([...errors, ...panelErrors]).toEqual([])
  await team.close()
})
