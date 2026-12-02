import posthog from 'posthog-js'

/**
 * Product events, and nothing else.
 *
 * Every option that could collect more than the funnel is off: no autocapture,
 * no pageviews (Vercel Analytics counts those), no session recording, no person
 * profiles, and no cookie — `persistence: 'memory'` keeps the anonymous id in
 * the page, which is all a funnel needs because every stage happens in one page
 * load. `respect_dnt` leaves a visitor who asked not to be tracked alone
 * (`plans/0012-observability-and-rent-preflight.md`, D3/D5).
 *
 * With no key — the development and test default — PostHog is never loaded, and
 * `$posthog` is undefined, which is what makes `useFunnel()` a no-op.
 */
export default defineNuxtPlugin(() => {
  const config = useRuntimeConfig()
  const options = config.public.posthog as {
    key?: string
    host?: string
    enabled?: string
  } | undefined
  const key = options?.key || ''
  if (!key || options?.enabled === 'false') return

  posthog.init(key, {
    api_host: options?.host || 'https://eu.i.posthog.com',
    autocapture: false,
    capture_pageview: false,
    capture_pageleave: false,
    disable_session_recording: true,
    person_profiles: 'identified_only',
    persistence: 'memory',
    respect_dnt: true,
    // A vendor request must not delay the first paint of a payment page.
    loaded: () => {}
  })

  return { provide: { posthog } }
})
