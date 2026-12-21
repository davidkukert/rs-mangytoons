import { createHash } from 'node:crypto'
import { existsSync, readFileSync } from 'node:fs'
import type { Page } from '@playwright/test'

/**
 * Recorded API traffic for the visual tests: the screens render real data
 * captured once from a seeded development stack (visual/record.spec.ts) and
 * replayed here, so screenshots do not depend on a running API, on signed
 * media URLs or on the current date.
 */
export type FixtureApp = 'reader' | 'admin'

export interface Fixture {
  /** epoch ms of the recording; the page clock is frozen there */
  now: number
  /** localStorage entries restored before the page loads (session with tokens replaced) */
  storage: Record<string, string>
  /** screen name → path */
  pages: Record<string, string>
  /** requestKey → GraphQL response body */
  responses: Record<string, unknown>
  /** media file name → content type */
  media: Record<string, string>
}

export const FIXTURE_DIR = new URL('./fixtures/', import.meta.url)
export const MEDIA_ORIGIN = 'https://media.fixture'
/** term typed in the header search when recording and when comparing */
export const SEARCH_TERM = 'jard'
/** where each app keeps its session tokens (web-core session-store) */
export const SESSION_KEYS: Record<FixtureApp, string> = { reader: 'mt.session', admin: 'admin.mt.session' }

function canonical(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(canonical)
  if (value && typeof value === 'object') {
    return Object.fromEntries(Object.entries(value).sort(([a], [b]) => a.localeCompare(b)).map(([k, v]) => [k, canonical(v)]))
  }
  return value
}

/** Stable key of a GraphQL request body (query text + variables). */
export function requestKey(postData: string | null): string {
  const { query, variables } = JSON.parse(postData ?? '{}') as { query?: string, variables?: unknown }
  const text = `${(query ?? '').replace(/\s+/g, ' ').trim()}\n${JSON.stringify(canonical(variables ?? {}))}`
  return createHash('sha1').update(text).digest('hex').slice(0, 20)
}

export function fixturePath(app: FixtureApp): URL {
  return new URL(`${app}.json`, FIXTURE_DIR)
}

export function loadFixture(app: FixtureApp): Fixture {
  const file = fixturePath(app)
  if (!existsSync(file)) throw new Error(`missing ${file.pathname}: run the recorder (see e2e/README.md)`)
  return JSON.parse(readFileSync(file, 'utf8')) as Fixture
}

/**
 * Serves the recorded API responses and media to `page`, freezes its clock at
 * the recording time and restores the recorded session. Returns the list of
 * requests that had no recording (the test should assert it stays empty).
 */
export async function replay(page: Page, app: FixtureApp): Promise<{ fixture: Fixture, missing: string[] }> {
  const fixture = loadFixture(app)
  const missing: string[] = []
  await page.clock.setFixedTime(fixture.now)
  await page.addInitScript((entries) => {
    for (const [key, value] of entries) localStorage.setItem(key, value)
  }, Object.entries(fixture.storage))
  await page.route('**/graphql', async (route) => {
    const key = requestKey(route.request().postData())
    const body = fixture.responses[key]
    if (body === undefined) {
      missing.push(`${key}: ${(route.request().postData() ?? '').slice(0, 160)}`)
      return route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify({ errors: [{ message: 'not recorded' }] }) })
    }
    return route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(body) })
  })
  await page.route(`${MEDIA_ORIGIN}/**`, async (route) => {
    const name = new URL(route.request().url()).pathname.slice(1)
    const type = fixture.media[name]
    if (!type) return route.fulfill({ status: 404 })
    return route.fulfill({ status: 200, contentType: type, body: readFileSync(new URL(`media/${name}`, FIXTURE_DIR)) })
  })
  return { fixture, missing }
}
