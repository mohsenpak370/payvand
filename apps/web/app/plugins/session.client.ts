/**
 * Validates any session restored from localStorage after hydration, so the
 * header does not show stale account state for an expired token.
 *
 * It also re-reads the account whenever the app comes back to the front. A
 * wallet linked in the wallet's own browser changes the account somewhere this
 * app cannot hear about, which matters most in the installed iPhone app: the
 * person finishes in the wallet and switches back by hand.
 */
import { shouldRefreshOnReturn } from '~/utils/refreshOnReturn'

export default defineNuxtPlugin((nuxtApp) => {
  const { ensureSession, refreshUser } = useAuth()
  let lastRefresh = 0

  nuxtApp.hook('app:mounted', () => {
    void ensureSession()
    lastRefresh = Date.now()
  })

  document.addEventListener('visibilitychange', () => {
    const now = Date.now()
    if (!shouldRefreshOnReturn(document.visibilityState, now, lastRefresh)) return
    lastRefresh = now
    void refreshUser()
  })
})
