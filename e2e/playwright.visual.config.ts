import { defineConfig, devices } from '@playwright/test'

/**
 * Visual regression tests (design system gallery + main screens), see
 * e2e/README.md. Screenshots are only comparable when rendered by the same
 * browser build and fonts, so they run inside the official Playwright image:
 *   bash e2e/scripts/visual.sh            # compare
 *   bash e2e/scripts/visual.sh --update   # accept new screenshots
 * The `record` project captures the API fixtures from a local seeded stack.
 */
const recording = process.env.E2E_VISUAL_RECORD === '1'
if (!recording && process.env.E2E_VISUAL !== '1') {
  throw new Error('Visual tests run in the Playwright container: use `bash e2e/scripts/visual.sh` (or E2E_VISUAL_RECORD=1 to record fixtures).')
}

const chromium = { ...devices['Desktop Chrome'], channel: undefined }

export default defineConfig({
  testDir: './visual',
  outputDir: './visual/results',
  snapshotPathTemplate: '{testDir}/__screenshots__/{projectName}/{arg}{ext}',
  timeout: 60_000,
  fullyParallel: true,
  workers: recording ? 1 : 2,
  // a real change fails every time; the rare antialiasing noise of native
  // <select> texts does not
  retries: recording ? 0 : 2,
  reporter: process.env.CI ? [['list'], ['html', { open: 'never', outputFolder: './visual/results/report' }]] : 'list',
  expect: {
    // the container renders deterministically: any changed pixel is a real change
    toHaveScreenshot: { animations: 'disabled', caret: 'hide', scale: 'css', maxDiffPixels: 0 },
  },
  // reduced motion: the home carousel does not rotate and transitions are off
  use: { locale: 'pt-BR', timezoneId: 'America/Sao_Paulo', reducedMotion: 'reduce', serviceWorkers: 'block' },
  projects: recording
    ? [{ name: 'record', testMatch: 'record.spec.ts', use: { ...devices['Desktop Chrome'], channel: process.env.E2E_BROWSER_CHANNEL || undefined } }]
    : [
        { name: 'mobile', testMatch: '*.visual.ts', use: { ...chromium, viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, deviceScaleFactor: 1 } },
        { name: 'tablet', testMatch: '*.visual.ts', use: { ...chromium, viewport: { width: 768, height: 1024 }, deviceScaleFactor: 1 } },
        { name: 'desktop', testMatch: '*.visual.ts', use: { ...chromium, viewport: { width: 1366, height: 860 }, deviceScaleFactor: 1 } },
      ],
})
