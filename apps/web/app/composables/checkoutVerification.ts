import { address } from '@vue-solana/nuxt/kit'
import {
  parseQrPayload,
  paymentOptions,
  shortPaymentLink,
  type PaymentQrPayload,
  type PaymentOption
} from './usePaymentApi'
import { derivePaymentPda, deriveTokenPaymentPda, mintForCurrency } from './usePaymentProgram'
import { apiErrorMessage } from '~/utils/apiError'

/**
 * Paying from the allowance needs no wallet approval, so the buyer's consent is
 * the press itself: the button has to be held for this long, or nothing is
 * sent. Nothing pays on its own, so a reload, a back navigation or a link
 * preview can never charge anyone.
 */
export const HOLD_TO_PAY_MS = 3_000
/** How often the hold's fill and elapsed time are recomputed. */
export const HOLD_TICK_MS = 50
export const STATUS_POLL_MS = 5_000

/**
 * What the page can offer right now. The order is the priority: a paid invoice
 * is a receipt, and the allowance is always preferred over a wallet approval —
 * but only the buyer's press ever starts a payment.
 *
 * `pick`    no wallet in this browser yet → offer the wallet list
 * `wallet`  a connected wallet approves it (`budgetState === null` there means
 *           no allowance exists yet, so the page offers to set one up)
 * `setup`   a budget exists, but this device holds no session key for it
 * `silent`  the allowance covers it: one deliberate, held press pays it
 * `expired` the one-time link lapsed unpaid → nothing is offered
 */
export type CheckoutOfferStage
  = | 'loading'
    | 'invalid'
    | 'settled'
    | 'confirming'
    | 'expired'
    | 'silent'
    | 'wallet'
    | 'setup'
    | 'pick'

/**
 * Proves a code names what it charges: the program binds the seller, the
 * reference, the currency and the price into each invoice address, so details
 * edited apart cannot derive the address the code carries. Returns the options
 * it checked — every way that code can be paid.
 *
 * Shared with the scanner, which checks a code before showing any payment UI:
 * a code read off a printout has to fail at the camera, not one screen later.
 */
export async function verifyPaymentCode(parsed: PaymentQrPayload): Promise<PaymentOption[]> {
  const offered = paymentOptions(parsed)
  if (!offered.length) throw new Error(appT('errors.noPrice'))

  for (const option of offered) {
    const derived = option.currency === 'sol'
      ? await derivePaymentPda(
          address(parsed.seller),
          address(parsed.reference),
          option.amount
        )
      : await deriveTokenPaymentPda(
          address(parsed.seller),
          address(parsed.reference),
          address(option.mint),
          option.amount
        )
    if (derived !== option.payment_pda) {
      throw new Error(appT('errors.detailsMismatch'))
    }
  }

  return offered
}

/**
 * Turns any payment code into one that carries its invoice. A short link is
 * looked up, and the answer is held to what the link says before anyone sees
 * it, so neither an edited link nor a wrong row can change what is paid:
 *
 * - every address must derive from the seller, the reference and the price;
 * - one of them must be the address the link names, which ties the seller and
 *   the reference to the code the buyer scanned;
 * - the currencies and prices must be the link's own, all of them;
 * - a token must be that currency's real mint.
 *
 * Any other code comes back unchanged: it is checked by `verifyPaymentCode`.
 */
export async function resolvePaymentCode(
  raw: string,
  fetchCode: (id: string, key: string) => Promise<{ qrPayload: string }>
): Promise<string> {
  const link = shortPaymentLink(raw)
  if (!link) return raw

  let answer: { qrPayload: string }
  try {
    answer = await fetchCode(link.id, link.key)
  } catch (cause) {
    throw new Error(apiErrorMessage(cause, appT('errors.unreadableLink')), { cause })
  }

  const invoice = parseQrPayload(answer.qrPayload)
  const offered = await verifyPaymentCode(invoice)
  const matches = invoice.id === link.id
    && offered.some(option => option.payment_pda === link.id)
    && offered.length === Object.keys(link.prices).length
    && offered.every(option =>
      link.prices[option.currency] === option.amount
      && (option.currency === 'sol'
        || mintForCurrency(option.currency, invoice.cluster) === option.mint)
    )
  if (!matches) throw new Error(appT('errors.detailsMismatch'))

  return JSON.stringify({
    ...invoice,
    key: link.key,
    currency: link.fiat,
    design: link.design
  })
}
