import * as Sentry from '@sentry/nuxt'
import { scrubEvent } from './app/utils/sentry'

/**
 * Errors only, from the Nitro server: the shop page's render and the OG image
 * route. Same budget, same kill switch, same scrub as the browser config — the
 * server is where a request's headers and body actually arrive.
 */
const config = useRuntimeConfig()
const sentry = config.public.sentry as { dsn?: string, enabled?: string, environment?: string }
const dsn = sentry?.dsn || ''

if (dsn && sentry?.enabled !== 'false') {
  Sentry.init({
    dsn,
    environment: sentry.environment || 'production',
    release: config.public.version,
    tracesSampleRate: 0,
    // The request itself is what must not be kept: its headers carry the
    // session, and its body can carry an invoice. `scrubEvent` drops both.
    beforeSend: event => scrubEvent(event)
  })
}
