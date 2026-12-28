import { expect, test } from '@playwright/test'
import { READER_URL } from '../env'

test.use({ serviceWorkers: 'allow' })

test.describe('installable reader (PWA)', () => {
  test('manifest, service worker, offline shell and nothing private cached', async ({ page, context }) => {
    await page.goto(READER_URL)
    await expect(page.getByRole('heading', { name: 'Novos capítulos' })).toBeVisible()

    // installable: manifest with name, standalone display and icons
    const href = await page.locator('link[rel="manifest"]').getAttribute('href')
    const manifest = await (await page.request.get(new URL(href!, READER_URL).toString())).json() as {
      name: string, display: string, start_url: string, icons: { sizes: string, purpose: string }[]
    }
    expect(manifest).toMatchObject({ name: 'Mangytoons', display: 'standalone', start_url: '/' })
    expect(manifest.icons.map(i => `${i.sizes} ${i.purpose}`)).toEqual(expect.arrayContaining(['192x192 any', '512x512 any', '512x512 maskable']))

    // the worker takes control and caches the build assets
    await page.waitForFunction(async () => (await navigator.serviceWorker.ready).active?.state === 'activated')
    await page.reload()
    await expect(page.getByRole('heading', { name: 'Novos capítulos' })).toBeVisible()
    await expect.poll(() => page.evaluate(() => navigator.serviceWorker.controller !== null)).toBe(true)
    const cached = await page.evaluate(async () => {
      const urls: string[] = []
      for (const name of await caches.keys()) {
        for (const req of await (await caches.open(name)).keys()) urls.push(req.url)
      }
      return urls
    })
    expect(cached.some(u => u.includes('/_nuxt/'))).toBe(true)
    // only same-origin static files: no API responses, no signed media
    const origin = new URL(READER_URL).origin
    expect(cached.filter(u => !u.startsWith(origin))).toEqual([])
    expect(cached.filter(u => /graphql|X-Amz|\/media\//i.test(u))).toEqual([])

    // offline: the app shell still opens (data shows the friendly error state)
    await context.setOffline(true)
    await page.reload()
    await expect(page.getByRole('link', { name: /Mangytoons/ }).first()).toBeVisible()
    await expect(page.getByRole('navigation', { name: 'Principal' })).toBeVisible()
    // with its styles: a page drawn by the server doesn't need these files, and still keeps them
    expect(await page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--surface-2'))).not.toBe('')
    await context.setOffline(false)
  })
})
