/**
 * A page drawn by the server brings its state, and there nobody has an account,
 * a theme or an answer about ads. Without this, the empty values would win: the
 * person would be signed out, lose the downloads and be asked about ads again.
 */
const OURS = ['tokens', 'user', 'session-ready', 'ad-choices', 'theme-preference', 'theme-system', 'downloads-access', 'reader-settings']

export default defineNuxtPlugin((app) => {
  if (!app.payload.serverRendered) return
  for (const key of OURS) app.payload.state[`$s${key}`] = undefined
})
