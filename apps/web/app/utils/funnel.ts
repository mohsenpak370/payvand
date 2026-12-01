/**
 * The funnel's whole vocabulary, and the guard that keeps it to that.
 *
 * A payment is five stages, and a drop-out is one reason from a closed list. The
 * point of writing the list down here rather than at each call site is that
 * nothing else can be sent: an event not named below is dropped, a prop not
 * named below is dropped, and a string that is not one of the enumerated values
 * is dropped. Error text, a wallet address, an amount, an invoice id and a memo
 * therefore cannot ride along, however a caller calls it
 * (`plans/0012-observability-and-rent-preflight.md`, D4/D5).
 */

import type { CheckoutFailureCode, CheckoutStage } from './checkoutError'

/** Where the buyer met the checkout. */
export type CheckoutSurface = 'shop_menu' | 'payment_link' | 'reusable' | 'shop'

/** Who signed the settle, which is what makes a payment comparable. */
export type PaymentMethod = 'wallet_relayer' | 'self_paid' | 'allowance'

export type FunnelEvent
  = | 'shop_menu_viewed'
    | 'checkout_opened'
    | 'checkout_wallet_connected'
    | 'shop_invoice_created'
    | 'checkout_prepared'
    | 'checkout_wallet_signed'
    | 'checkout_self_paid'
    | 'checkout_allowance_paid'
    | 'checkout_settled'
    | 'checkout_failed'

/** Each event's props, and only these. */
export type FunnelProps = {
  shop_menu_viewed: { currency: string, product_count: number }
  checkout_opened: { surface: CheckoutSurface, currency_count: number, has_items: boolean }
  checkout_wallet_connected: { surface: CheckoutSurface, wallet_family: 'injected' | 'deep_link' | 'none' }
  shop_invoice_created: { currency: string, line_count: number }
  checkout_prepared: { currency: string, method: PaymentMethod }
  checkout_wallet_signed: { currency: string, method: PaymentMethod }
  checkout_self_paid: { currency: string }
  checkout_allowance_paid: { currency: string }
  checkout_settled: { currency: string, method: PaymentMethod, seconds_to_settle: number }
  /**
   * Where the buyer dropped and why. This is the one event that carries no
   * currency: a load failure has none to name, and an invented one would be
   * worse than the missing column.
   */
  checkout_failed: { stage: CheckoutStage, reason: CheckoutFailureCode }
}

/** A prop that carries a fixed value, and the values it may carry. */
const ENUMS: Record<string, readonly string[]> = {
  currency: ['sol', 'usdc', 'eurc'],
  surface: ['shop_menu', 'payment_link', 'reusable', 'shop'],
  method: ['wallet_relayer', 'self_paid', 'allowance'],
  wallet_family: ['injected', 'deep_link', 'none'],
  stage: ['load', 'price', 'prepare', 'sign', 'send', 'settle'],
  reason: [
    'wallet_short_on_price',
    'wallet_leaves_unrentable_balance',
    'payment_needs_sol',
    'sponsor_paused',
    'prepared_mismatch',
    'wallet_rejected',
    'chain_rejected',
    'invoice_too_small',
    'treasury_missing',
    'config_unavailable',
    'balance_unreadable',
    'unknown'
  ]
}

/** A prop that counts something. A count is never an amount, in any unit. */
const COUNTS = new Set(['product_count', 'currency_count', 'line_count', 'seconds_to_settle'])

/** A prop that is simply true or false. */
const FLAGS = new Set(['has_items'])

const EVENTS: readonly FunnelEvent[] = [
  'shop_menu_viewed',
  'checkout_opened',
  'checkout_wallet_connected',
  'shop_invoice_created',
  'checkout_prepared',
  'checkout_wallet_signed',
  'checkout_self_paid',
  'checkout_allowance_paid',
  'checkout_settled',
  'checkout_failed'
]

/**
 * The props as they may be sent: only known keys, only values of the right
 * shape. `null` for an event that is not on the list, which is what a stray
 * `capture('click', …)` gets.
 */
export function cleanProps(
  event: string,
  props: Record<string, unknown>
): Record<string, unknown> | null {
  if (!EVENTS.includes(event as FunnelEvent)) return null
  const clean: Record<string, unknown> = {}
  for (const [key, value] of Object.entries(props)) {
    const allowed = ENUMS[key]
    if (allowed) {
      // An enum prop is a fixed value or nothing: a wallet address in the
      // `currency` slot is not a currency, so it does not leave the page.
      if (typeof value === 'string' && allowed.includes(value)) clean[key] = value
      continue
    }
    if (COUNTS.has(key)) {
      if (typeof value === 'number' && Number.isFinite(value) && value >= 0) {
        clean[key] = Math.round(value)
      }
      continue
    }
    if (FLAGS.has(key)) {
      if (typeof value === 'boolean') clean[key] = value
    }
  }
  return clean
}
