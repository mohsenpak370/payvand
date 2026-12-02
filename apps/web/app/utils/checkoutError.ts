/**
 * Why a checkout stopped, in the one vocabulary analytics may carry.
 *
 * A buyer reads the message; the funnel reads the code. Error text is never sent
 * anywhere — it can quote an address, an amount or a program log — so every
 * refusal has a code from this list and nothing else
 * (`plans/0012-observability-and-rent-preflight.md`, D5).
 */

export type CheckoutFailureCode
  = | 'wallet_short_on_price'
    | 'wallet_leaves_unrentable_balance'
    | 'payment_needs_sol'
    | 'sponsor_paused'
    | 'prepared_mismatch'
    | 'wallet_rejected'
    | 'chain_rejected'
    | 'invoice_too_small'
    | 'treasury_missing'
    | 'config_unavailable'
    | 'balance_unreadable'
    | 'unknown'

/** Where in the checkout the buyer dropped. */
export type CheckoutStage = 'load' | 'price' | 'prepare' | 'sign' | 'send' | 'settle'

/** A refusal the checkout chose, carrying both what the buyer reads and its code. */
export class CheckoutFailure extends Error {
  readonly code: CheckoutFailureCode

  constructor(code: CheckoutFailureCode, message: string) {
    super(message)
    this.name = 'CheckoutFailure'
    this.code = code
  }
}

/**
 * Every wallet's own wording for "the buyer closed the prompt". Wallets disagree
 * on everything else; this is the one case the page must not report as a failed
 * payment, because nothing was sent.
 */
const REJECTION = /reject|denied|declin|cancel/i

/** True when the cause is the buyer dismissing the wallet's prompt. */
export function walletRejected(cause: unknown): boolean {
  const error = cause as { code?: unknown, name?: unknown, message?: unknown } | null
  if (!error) return false
  // The wallet standard's code for a refused request.
  if (error.code === 4001) return true
  return REJECTION.test(`${error.name ?? ''} ${error.message ?? ''}`)
}

/**
 * The buyer's message and the funnel's code for anything a checkout throw can
 * carry. The API explains a refused send in `{ error }`, which `$fetch` buries in
 * the thrown value's `data`: without reading it the buyer sees "400 Bad Request"
 * and nothing about what was objected to.
 */
export function checkoutFailure(
  cause: unknown,
  fallback: string
): { code: CheckoutFailureCode, message: string } {
  const data = (cause as { data?: { error?: unknown } } | null)?.data
  const fromApi = data && typeof data.error === 'string' && data.error.trim() ? data.error : ''
  const message
    = fromApi
      || (cause instanceof Error && cause.message ? cause.message : '')
      || fallback

  if (cause instanceof CheckoutFailure) return { code: cause.code, message }
  if (walletRejected(cause)) return { code: 'wallet_rejected', message }
  // A settle the API refused is the chain's answer; anything else is a fault the
  // page has no name for.
  return { code: fromApi ? 'chain_rejected' : 'unknown', message }
}
