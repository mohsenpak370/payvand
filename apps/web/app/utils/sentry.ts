/**
 * What a crash report is not allowed to carry.
 *
 * A payment page's URL, body and headers are full of the things a crash report
 * must never keep: wallet addresses, an invoice, a session token. Sentry is a
 * third party with its own retention, so the event keeps the stack and the
 * route and loses the rest (`plans/0012-observability-and-rent-preflight.md`,
 * D6).
 */

/** The headers that carry a credential, deleted rather than redacted. */
const SECRET_HEADERS = ['authorization', 'cookie', 'set-cookie', 'x-api-key']

/**
 * A query parameter whose value names a person's wallet or an invoice, or opens
 * a wallet step: a link or allowance ticket (`ticket`), and on `/wallet/return`
 * the relay session, its answer key and the wallet's sealed answer (`s`, `k`,
 * `data`, `nonce`). A name ending in one of the words counts too, so a wallet's
 * `phantom_encryption_public_key` is caught as `key`.
 */
const SENSITIVE_PARAM
  = /(^|[?&\s])(\w*(?:wallet|address|endpoint|invoice|payment|token|key|email)|ticket|data|nonce|s|k)=[^&\s]*/gi

type ScrubbableEvent = {
  request?: {
    data?: unknown
    headers?: Record<string, string>
    query_string?: string
    url?: string
  }
}

/** A query string with every wallet-shaped value reduced to its key. */
export function scrubQuery(query: string): string {
  return query.replace(SENSITIVE_PARAM, '$1$2=[Filtered]')
}

/**
 * The event without a body, without a credential and without the addresses its
 * query string named. Everything else — the stack, the release, the route — is
 * what the report is for.
 */
export function scrubEvent<T>(event: T): T {
  const request = (event as ScrubbableEvent).request
  if (!request) return event
  delete request.data
  if (request.headers) {
    const kept: Record<string, string> = {}
    for (const [name, value] of Object.entries(request.headers)) {
      // A credential is dropped, and a wallet passed as a header value is as
      // identifying as one in the query string.
      if (SECRET_HEADERS.includes(name.toLowerCase())) continue
      kept[name] = typeof value === 'string' ? scrubQuery(value) : value
    }
    request.headers = kept
  }
  if (typeof request.query_string === 'string') {
    request.query_string = scrubQuery(request.query_string)
  }
  if (typeof request.url === 'string') {
    const [path, query] = request.url.split('?', 2)
    request.url = query ? `${path}?${scrubQuery(query)}` : path
  }
  return event
}
