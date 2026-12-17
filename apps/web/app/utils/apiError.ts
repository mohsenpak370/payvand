/**
 * Pulls the message out of an API failure. `$fetch` puts the response body in
 * `error.data` for non-2xx answers, and the Axum API always answers with
 * `{ "error": "..." }`. Anything else falls back to a generic message so a
 * network error never surfaces as raw internals.
 */
export function apiErrorMessage(error: unknown, fallback: string): string {
  if (typeof error === 'object' && error !== null && 'data' in error) {
    const data = (error as { data?: unknown }).data
    if (typeof data === 'object' && data !== null && 'error' in data) {
      const message = (data as { error?: unknown }).error
      if (typeof message === 'string' && message.length > 0) return message
    }
  }
  // ofetch's own message ("[POST] "https://…": 400") names the request, not
  // what went wrong, so a failure without a body falls back too.
  if (
    error instanceof Error
    && error.message
    && error.name !== 'FetchError'
    && !error.message.startsWith('FetchError')
  ) {
    return error.message
  }
  return fallback
}

/**
 * Whether a Solana RPC request was turned away by the endpoint itself rather
 * than answered: Kit's `SOLANA_ERROR__RPC__TRANSPORT_HTTP_ERROR` (#8100002), a
 * rate limit (HTTP 429) most of the time. Its own message is a code to decode,
 * which nobody can act on; "the network is busy, try again" is the truth.
 */
export function isRpcTransportError(error: unknown): boolean {
  if (typeof error !== 'object' || error === null) return false
  const context = (error as { context?: { __code?: unknown } }).context
  if (context?.__code === 8100002) return true
  const message = (error as { message?: unknown }).message
  return typeof message === 'string' && message.includes('#8100002')
}
