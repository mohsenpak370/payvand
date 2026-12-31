import { address, type Address } from '@vue-solana/nuxt/kit'
import { kidsPracticePath, type KidsCurrency } from '#shared/kids'
import { verifyPaymentCode } from '~/composables/checkoutVerification'
import { createReference, deriveTokenPaymentPda, mintForCurrency } from '~/composables/usePaymentProgram'
import type { PaymentQrPayload } from '~/composables/usePaymentApi'
import { isKidsCurrency } from './kidsProfile'

/**
 * A practice payment code. The link is the whole invoice, so no account and no
 * API call is needed to make one, and its few fields keep the QR easy to scan.
 * The parameter names are ones `utils/sentry.ts` already filters.
 */
export interface KidsInvoice {
  /** The invoice's address on chain, which binds the four fields below. */
  id: Address
  seller: Address
  reference: Address
  currency: KidsCurrency
  /** In the coin's base units (six decimals). */
  amount: number
}

const BASE58_KEY = /^[1-9A-HJ-NP-Za-km-z]{32,44}$/
const FIELDS = ['payment', 'wallet', 'key', 'coin', 'amount'] as const

function mintOf(currency: KidsCurrency, cluster: string): Address {
  const mint = mintForCurrency(currency, cluster)
  if (!mint) throw new Error(`${currency} has no mint on ${cluster}`)
  return mint
}

export async function createKidsInvoice(
  seller: Address,
  currency: KidsCurrency,
  amount: number,
  cluster: string
): Promise<KidsInvoice> {
  const reference = createReference()
  const id = await deriveTokenPaymentPda(seller, reference, mintOf(currency, cluster), amount)
  return { id, seller, reference, currency, amount }
}

/** The path a code opens; the QR puts the origin in front of it. */
export function kidsInvoicePath(invoice: KidsInvoice): string {
  const query = new URLSearchParams({
    payment: invoice.id,
    wallet: invoice.seller,
    key: invoice.reference,
    coin: invoice.currency,
    amount: String(invoice.amount)
  })
  return `${kidsPracticePath()}?${query}`
}

/** The invoice as the checkout's own checks read it. */
export function kidsInvoicePayload(invoice: KidsInvoice, cluster: string): PaymentQrPayload {
  return {
    v: 1,
    id: invoice.id,
    seller: invoice.seller,
    reference: invoice.reference,
    amount_lamports: 0,
    options: [{
      currency: invoice.currency,
      mint: mintOf(invoice.currency, cluster),
      decimals: 6,
      amount: invoice.amount,
      payment_pda: invoice.id
    }],
    memo: '',
    cluster,
    endpoint: ''
  }
}

/**
 * Reads a scanned or opened kids link. Null for anything else, and for a link
 * whose details were changed: they no longer derive the address it names.
 */
export async function readKidsInvoice(text: string, cluster: string): Promise<KidsInvoice | null> {
  let url: URL
  try {
    url = new URL(text.trim(), 'https://link.invalid')
  } catch {
    return null
  }
  if (url.pathname.replace(/\/$/, '') !== kidsPracticePath()) return null
  const values = FIELDS.map(name => url.searchParams.getAll(name))
  if (values.some(found => found.length !== 1)) return null
  const [id, seller, reference, currency, amount] = values.map(found => found[0]!) as
    [string, string, string, string, string]
  if (![id, seller, reference].every(key => BASE58_KEY.test(key))) return null
  if (!isKidsCurrency(currency) || !/^[1-9]\d{0,14}$/.test(amount)) return null
  try {
    const invoice: KidsInvoice = {
      id: address(id),
      seller: address(seller),
      reference: address(reference),
      currency,
      amount: Number(amount)
    }
    await verifyPaymentCode(kidsInvoicePayload(invoice, cluster))
    return invoice
  } catch {
    return null
  }
}
