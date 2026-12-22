import { defineConfig, devices } from '@playwright/test'

/**
 * End-to-end tests against running services (see e2e/README.md):
 * API + reader + admin must already be up, with the development seed applied.
 */
const channel = process.env.E2E_BROWSER_CHANNEL || undefined
// staging stacks with a private CA (Caddy `tls internal`); never against production
const ignoreHTTPSErrors = process.env.E2E_IGNORE_HTTPS_ERRORS === '1'

export default defineConfig({
  testDir: './tests',
  timeout: 60_000,
  expect: { timeout: 10_000 },
  fullyParallel: false,
  workers: 1,
  // no retries: tests register accounts and sign-up is rate limited per IP
  retries: 0,
  reporter: process.env.CI ? [['list'], ['html', { open: 'never' }]] : 'list',
  globalTeardown: './teardown.ts',
  use: {
    // a control that never appears fails here, not at the end of the test
    actionTimeout: 20_000,
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure',
    channel,
    ignoreHTTPSErrors,
    // the reader's service worker caches static files; only pwa.spec.ts
    // turns it on, so every other test starts from the network
    serviceWorkers: 'block',
  },
  projects: [
    { name: 'desktop', use: { ...devices['Desktop Chrome'], channel } },
  ],
})
