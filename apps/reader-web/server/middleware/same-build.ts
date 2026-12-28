/**
 * While a new version starts, the web server and this one may be of different
 * builds, whose files don't match: then the page isn't drawn.
 */
export default defineEventHandler((event) => {
  if (event.path === '/healthz') return 'ok'
  const asked = getRequestHeader(event, 'x-mt-build')
  if (asked && asked !== useRuntimeConfig(event).app.buildId) {
    setResponseStatus(event, 503)
    return 'another build'
  }
})
