import * as Sentry from '@sentry/nuxt'
import { scrubEvent } from './app/utils/sentry'

/**
 * Errors only, from the browser.
 *
 * No tracing and no replay: the free Developer plan is a budget of 5 000
 * exceptions a month, and `tracesSampleRate`/`replaysSessionSampleRate` would
 * spend it on transactions and screen recordings instead. With no DSN — the
 * development and test default — nothing is initialized and nothing is sent,
 * and `NUXT_PUBLIC_SENTRY_ENABLED=false` turns capture off without a code
 * change (`plans/0012-observability-and-rent-preflight.md`).
 */
const config = useRuntimeConfig()
const sentry = config.public.sentry as { dsn?: string, enabled?: string, environment?: string }
const dsn = sentry?.dsn || ''

if (dsn && sentry?.enabled !== 'false') {
  Sentry.init({
    dsn,
    environment: sentry.environment || (import.meta.dev ? 'development' : 'production'),
    release: config.public.version,
    tracesSampleRate: 0,
    replaysSessionSampleRate: 0,
    replaysOnErrorSampleRate: 0,
    // A crash report must not become a credential or address log: this SDK has
    // no `sendDefaultPii` switch, so the scrubber is the guard, and it strips
    // the body, the authorization/cookie headers and every wallet-shaped query
    // value before the event leaves the page.
    beforeSend: event => scrubEvent(event)
  })
}
