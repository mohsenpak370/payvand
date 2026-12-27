/**
 * Liveness check for the uptime monitor.
 *
 * The monitor used to request `/`, and every check paid for a full server
 * render of the home page. This answers from the same server function without
 * rendering anything, so a check proves the function is up for a few
 * milliseconds of CPU. `no-store` keeps the CDN from answering for it: a cached
 * reply would say the site is up while the function is down.
 *
 * It lives outside `/api` on purpose: `/api/health` is the Axum API's own check,
 * and in dev the proxy sends it there, so a Nitro route of that name would only
 * ever answer in production.
 */
export default defineEventHandler((event) => {
  setResponseHeader(event, 'cache-control', 'no-store')
  return { status: 'ok' }
})
