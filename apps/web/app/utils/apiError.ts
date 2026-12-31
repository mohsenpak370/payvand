import { priceInCurrency } from '~/composables/useShop'

/** What an API failure body may carry. `code` names a refusal and is stable. */
interface ApiErrorBody {
  error?: unknown
  code?: unknown
  currency?: unknown
  minimum?: unknown
  amount?: unknown
}

function apiErrorBody(error: unknown): ApiErrorBody | null {
  if (typeof error !== 'object' || error === null || !('data' in error)) return null
  const { data } = error
  return typeof data === 'object' ? data : null
}

/** The stable `code` of a refusal the API names, or null when it has none. */
export function apiErrorCode(error: unknown): string | null {
  const code = apiErrorBody(error)?.code
  return typeof code === 'string' ? code : null
}

/** The `error` sentence of an API failure body, or null when it has none. */
function apiErrorSentence(error: unknown): string | null {
  const message = apiErrorBody(error)?.error
  return typeof message === 'string' && message.length > 0 ? message : null
}

/**
 * Pulls the message out of an API failure. `$fetch` puts the response body in
 * `error.data` for non-2xx answers, and the Axum API always answers with
 * `{ "error": "..." }`. Anything else falls back to a generic message so a
 * network error never surfaces as raw internals.
 */
export function apiErrorMessage(error: unknown, fallback: string): string {
  const sentence = apiErrorSentence(error)
  if (sentence) return sentence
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

/** The API's stable codes for a refused price, and what each one says. */
const PRICE_REFUSALS: Record<string, { messageKey: string, field: 'minimum' | 'amount', param: string }> = {
  price_too_small: { messageKey: 'sell.priceTooSmall', field: 'minimum', param: 'min' },
  discount_too_large: { messageKey: 'sell.discountTooLarge', field: 'minimum', param: 'min' },
  discount_exceeds_price: { messageKey: 'shopMenu.discountExceedsPrice', field: 'amount', param: 'amount' }
}

/**
 * `apiErrorMessage` for a request that sets, charges or discounts a price: a
 * refusal the API names is said in the reader's own language, with the minimum
 * or the discount it carries in the currency's base units.
 */
export function priceErrorMessage(
  error: unknown,
  t: (key: string, params: Record<string, string>) => string,
  fallback: string
): string {
  const body = apiErrorBody(error)
  const refusal = typeof body?.code === 'string' ? PRICE_REFUSALS[body.code] : undefined
  const units = refusal && body?.[refusal.field]
  if (
    body && refusal
    && typeof units === 'number'
    && (body.currency === 'sol' || body.currency === 'usdc' || body.currency === 'eurc')
  ) {
    return t(refusal.messageKey, { [refusal.param]: priceInCurrency(units, body.currency) })
  }
  return apiErrorMessage(error, fallback)
}

/**
 * Whether an API failure means the buyer typed an unknown or badly formed
 * discount code. The API answers these with one of two fixed sentences; the
 * cart replaces them with the buyer's own language.
 */
export function isInvalidDiscountError(error: unknown): boolean {
  const message = apiErrorSentence(error)
  return message === 'That discount code is not valid.'
    || message === 'A discount code is 3 to 32 letters, numbers, dashes or underscores.'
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
