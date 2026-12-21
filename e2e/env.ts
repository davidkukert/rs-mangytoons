/** Service locations and credentials used by the end-to-end tests. */
export const READER_URL = process.env.E2E_READER_URL ?? 'http://localhost:3000'
export const ADMIN_URL = process.env.E2E_ADMIN_URL ?? 'http://localhost:3001'
export const API_URL = process.env.E2E_API_URL ?? 'http://127.0.0.1:8787/graphql'
export const ADMIN_LOGIN = process.env.E2E_ADMIN_LOGIN ?? 'admin@example.local'
export const ADMIN_PASSWORD = process.env.E2E_ADMIN_PASSWORD ?? process.env.SEED_ADMIN_PASSWORD ?? ''

/** Prefix of every title created by the tests (removed by the teardown). */
export const E2E_PREFIX = 'Obra E2E'
