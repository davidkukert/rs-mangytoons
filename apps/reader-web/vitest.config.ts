import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  resolve: {
    alias: { '#web-core': fileURLToPath(new URL('../../packages/web-core/src', import.meta.url)) },
  },
  test: {
    include: ['tests/unit/**/*.test.ts', '../../packages/web-core/tests/**/*.test.ts', '../../packages/ui/tests/**/*.test.ts'],
    environment: 'node',
  },
})
