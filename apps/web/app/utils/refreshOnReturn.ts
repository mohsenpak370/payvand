/**
 * A quick switch away and back (a notification, the app switcher) should not
 * cost a request each time, so returns closer together than this share one.
 */
export const REFRESH_ON_RETURN_GAP_MS = 5000

/** Whether coming back to the front should re-read the account. */
export function shouldRefreshOnReturn(
  visibility: DocumentVisibilityState,
  now: number,
  lastRefresh: number
): boolean {
  return visibility === 'visible' && now - lastRefresh >= REFRESH_ON_RETURN_GAP_MS
}
