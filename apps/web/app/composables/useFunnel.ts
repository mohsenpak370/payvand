import { cleanProps, type FunnelEvent, type FunnelProps } from '~/utils/funnel'

/**
 * The only way an event leaves the page.
 *
 * Two rules, both of them this function's whole job: nothing is sent that the
 * allowlist in `utils/funnel.ts` does not name, and nothing waits for the
 * vendor. A blocked script, an ad-blocker, a missing key or a vendor outage all
 * end the same way — silence — because a checkout must never depend on
 * analytics (`plans/0012-observability-and-rent-preflight.md`, D14).
 */
export function useFunnel() {
  const { $posthog } = useNuxtApp() as unknown as {
    $posthog?: { capture: (event: string, props: Record<string, unknown>) => void }
  }

  function capture<E extends FunnelEvent>(event: E, props: FunnelProps[E]): void {
    if (!$posthog) return
    const clean = cleanProps(event, props as Record<string, unknown>)
    if (!clean) return
    try {
      $posthog.capture(event, clean)
    } catch {
      // Analytics is never allowed to fail a payment.
    }
  }

  return { capture }
}
