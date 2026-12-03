import { injectAnalytics } from '@vercel/analytics/nuxt/runtime'
import { redactAnalyticsUrl } from '~/utils/analyticsUrl'

/**
 * Vercel Web Analytics: page views, counted without cookies.
 *
 * Wired here rather than through `@vercel/analytics/nuxt`, whose plugin takes no
 * options: this one passes `beforeSend`, so a payment link, a code or a reset
 * token is reported by its route and never by what it contains
 * (`utils/analyticsUrl.ts`). The privacy policy says what is collected.
 */
export default defineNuxtPlugin(() => {
  injectAnalytics({
    beforeSend: (event) => {
      const url = redactAnalyticsUrl(event.url)
      return url ? { ...event, url } : null
    }
  })
})
