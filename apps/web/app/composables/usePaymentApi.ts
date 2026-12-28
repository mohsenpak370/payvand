import { dropAccountCache, patchAccountCache, readThroughAccountCache } from '~/utils/accountCache'
import { formatRoundedAmount } from '~/utils/amountFormat'
import type { FiatCurrency } from './useFiat'

export type PaymentStatus = 'pending' | 'settled' | 'missing' | 'expired' | 'refunded'

/**
 * How long a one-time invoice stays payable. The API marks an unpaid invoice
 * `expired` after this (its own `INVOICE_EXPIRY_SECONDS`), and the page states
 * the same number to the seller who makes the link and the buyer who opens it.
 */
export const INVOICE_EXPIRY_HOURS = 48

export type { SupportedCurrency } from '#shared/currency'

/** `GET /api/config`: everything a quote needs, from one cached read. */
export interface ConfigResponse {
  cluster: string
  program_id: string
  admin: string
  fee_mode: 'seller' | 'buyer'
  /** Lamports `open_budget` parks on a session key. */
  session_fee_float: number
  fees: {
    fee_bps_below: number
    fee_bps_above: number
    sol_tier_lamports: number
    token_tier_base_units: number
    flat_usdc_base_units: number
    flat_eurc_base_units: number
    network_fee_lamports: number
    network_fee_usdc_base_units: number
    network_fee_eurc_base_units: number
  }
  mints: { usdc: string, eurc: string }
  /** Account sizes the rent minimums are quoted for. */
  spaces: Record<string, number>
  /** `getMinimumBalanceForRentExemption` for each size in `spaces`. */
  rent: Record<string, number>
}

/**
 * One way to pay an invoice: a currency, its price, and the address that price
 * is bound to. A seller who takes SOL and USDC puts two of these on one code,
 * and the buyer picks on their own screen.
 */
export interface PaymentOption {
  currency: SupportedCurrency
  /** The token mint; empty for native SOL. */
  mint: string
  /** 9 for SOL, 6 for the stablecoins. */
  decimals: number
  /** Price in the currency's base units. */
  amount: number
  payment_pda: string
}

export interface PaymentRecord {
  id: string
  status: PaymentStatus
  payment_pda: string
  seller: string
  reference: string
  amount_lamports: number
  /** Every currency this invoice accepts; one entry on a chain read. */
  options?: PaymentOption[]
  memo: string
  /** Empty on records read back from chain, which stores neither field. */
  name: string
  description: string
  /** The receipt, when the invoice was built from a shop. Empty on chain reads. */
  items?: PaymentItem[]
  /** The code attached while creating the invoice; null on chain reads. */
  discount?: PaymentDiscount | null
  /** Whether the buyer may apply one of the seller's codes themselves. */
  allow_discounts?: boolean
  cluster: string
  endpoint: string
  seller_user: string | null
  settled_by: string | null
  created_at_unix: number
  settled_at_unix: number
}

/**
 * One line of a receipt. Priced in lamports — the unit the invoice itself is
 * charged in — with the quantity kept beside it, so the buyer's screen can show
 * "2 × Flat white" rather than a total nobody can check.
 */
export interface PaymentItem {
  name: string
  quantity: number
  /** Unit price, not the line total. */
  amount_lamports: number
}

export interface SponsorInfo {
  /** False when the relayer has no key, is out of budget, or this account hit its cap. */
  available: boolean
  /**
   * Whether the relayer can still pay an allowance open for the named wallet
   * today. Its own daily caps are separate from the settle limits above, so the
   * budget page reads this one before it quotes a covered fee.
   */
  open_available?: boolean
  /**
   * Whether the relayer can still pay an allowance close for the named wallet
   * today. Closes have their own caps, separate from opens and settles.
   */
  close_available?: boolean
  /** The fee payer to name; null when there is no relayer at all. */
  address: string | null
  /** Lamports the relayer fronts for one settle, all refunded by that settle. */
  needs_lamports: number
  /**
   * Set when this caller is paused because several of their relayer-paid
   * payments failed on chain: `anonymous` (not signed in; signing in lifts it)
   * or `account`. The page explains it and offers no payment until
   * `paused_until` (unix seconds). See `docs/payment-costs.md`, "Limits".
   */
  paused?: 'anonymous' | 'account' | null
  paused_until?: number | null
}

/** The invoice a sponsored settle pays; the relayer builds the settle from it. */
export interface SponsoredSettleFields {
  buyer: string
  seller: string
  reference: string
  /** The invoice's mint; empty for a SOL invoice, which the relayer settles
   * with `settle_payment`. */
  mint: string
  amount: number
  memo: string
  cluster: string
  endpoint?: string
}

/** The settle the relayer built and signed as fee payer; the buyer's slot is empty. */
export interface SponsoredPrepared {
  /** Base64 wire transaction, relayer signature in slot 0. */
  transaction: string
  /** The relayer's signature, which is the transaction's id once it lands. */
  signature: string
}

export interface SponsoredSettleInput extends SponsoredSettleFields {
  /** Base64 wire transaction: the prepared one, with the buyer's signature added. */
  transaction: string
}

/**
 * The allowance a sponsored open sets up; the relayer builds the transaction
 * from these fields. Payvand pays the signature's network fee and nothing else:
 * the deposit, the account rent and the session key's float stay the buyer's.
 */
export interface SponsoredBudgetFields {
  buyer: string
  /** The allowance's mint; empty for a SOL allowance. */
  mint: string
  /** The monthly ceiling, in the currency's base units. */
  monthly_limit: number
  /** This device's session key, which spends the allowance afterwards. */
  session_key: string
  /** Retire the allowance first, which is how a new limit starts the month over. */
  restart: boolean
  memo: string
  cluster: string
  endpoint?: string
}

export interface SponsoredBudgetInput extends SponsoredBudgetFields {
  /** Base64 wire transaction: the prepared one, with the buyer's signature added. */
  transaction: string
}

/**
 * The allowances a sponsored close reclaims; the relayer builds one transaction
 * from these fields. Payvand pays the signature's network fee and nothing else:
 * the pots and the account rents come back to the buyer.
 */
export interface SponsoredCloseFields {
  buyer: string
  /** Each allowance's mint; an empty string means a SOL allowance. */
  mints: string[]
  memo: string
  cluster: string
  endpoint?: string
}

export interface SponsoredCloseInput extends SponsoredCloseFields {
  /** Base64 wire transaction: the prepared one, with the buyer's signature added. */
  transaction: string
}

export interface CreatePaymentInput {
  seller: string
  reference: string
  /** The currencies the seller accepts, each with its own price. */
  options: { currency: SupportedCurrency, amount: number }[]
  memo: string
  name?: string
  description?: string
  /** Receipt lines, when the invoice was built from the seller's shop. */
  items?: PaymentItem[]
  /** Code to bake into the invoice, priced against the seller's own codes. */
  discount_code?: string
  /**
   * Let the buyer pick one of the seller's codes on their own screen. An
   * invoice carries a code or offers the choice, never both.
   */
  allow_discounts?: boolean
  /**
   * The seller's own shop this invoice is made on. It lists the payment on
   * that shop's page; it is not part of the code the buyer scans.
   */
  shop_id?: string
  /** The products the cart contained, so a rating also reaches them. */
  product_ids?: string[]
  cluster: string
  endpoint?: string
}

export interface CreatePaymentResponse {
  payment: PaymentRecord
  qrPayload: string
}

/**
 * A reusable code: one offer — a price, a currency and the words around it —
 * that any buyer can pay, as often as they like. It is not an invoice: the chain
 * settles an invoice once, so every visit mints a fresh one from this offer.
 */
export interface ReusableLink {
  id: string
  seller: string
  cluster: string
  currency: SupportedCurrency
  /** Price in the currency's base units: lamports, or the token's own units. */
  amount: number
  memo: string
  name: string
  description: string
  /** The path the code opens, with this app's origin in front of it. */
  path: string
  created_at_unix: number
}

/** What a seller posts to store a reusable code. */
export interface CreateReusableLinkInput {
  seller: string
  currency: SupportedCurrency
  amount: number
  memo?: string
  name?: string
  description?: string
  shop_id?: string
  cluster: string
  endpoint?: string
}

/** Contents of the JSON blob the seller encodes into the QR code. */
export interface PaymentQrPayload {
  v: number
  id: string
  /** Opens the API's stored copy of this invoice; absent on older codes. */
  key?: string
  seller: string
  reference: string
  amount_lamports: number
  /** Every currency this invoice accepts. Absent on codes made before it. */
  options?: PaymentOption[]
  memo: string
  name?: string
  description?: string
  /** The receipt, when the seller priced the invoice from their shop. */
  items?: PaymentItem[]
  /** Attached at creation: the buyer's screen applies it without typing. */
  discount?: PaymentDiscount | null
  /** The seller lets the buyer apply one of their codes. */
  allow_discounts?: boolean
  cluster: string
  endpoint: string
  /** The seller's account id, so the buyer's screen can price their codes. */
  seller_user?: string | null
  /** The shop this invoice was made on, so its buyer can rate it. */
  shop_id?: string
  /**
   * The currency the seller reads prices in, stamped in when the invoice is
   * created, so a buyer anywhere sees the fiat figure in that currency.
   */
  currency?: FiatCurrency | null
  /**
   * The card design the seller chose, also stamped in at creation. Unknown
   * values fall back to the plain card — see `cardDesignOf`.
   */
  design?: string
}

export interface DiscountCode {
  id: string
  code: string
  percent_off: number
}

/** A discount an invoice carries in its own code. */
export interface PaymentDiscount {
  code: string
  percent_off: number
}

export interface ValidateDiscountInput {
  code: string
  /**
   * The seller's wallet address, taken from the payment code. The API resolves
   * the seller's account from it, so the percentage is always theirs.
   */
  seller: string
  price_lamports: number
  /** The wallet asking, so a code already spent by it is refused. */
  buyer?: string
}

export interface DiscountPreview {
  code: string
  percent_off: number
  discounted_lamports: number
  saved_lamports: number
}

/** What a short payment link says: which invoice, and what it costs. */
export interface ShortPaymentLink {
  id: string
  key: string
  /** The price in each accepted currency, in its base units. */
  prices: Partial<Record<SupportedCurrency, number>>
  /** How the page looks; neither changes what is owed. */
  fiat?: FiatCurrency
  design?: string
}

const LINK_CURRENCIES: readonly SupportedCurrency[] = ['sol', 'usdc', 'eurc']

export function shortLinkPath(link: ShortPaymentLink): string {
  const query = new URLSearchParams({ k: link.key })
  for (const currency of LINK_CURRENCIES) {
    const amount = link.prices[currency]
    if (amount !== undefined) query.set(currency, String(amount))
  }
  if (link.fiat) query.set('fiat', link.fiat)
  if (link.design && link.design !== 'classic') query.set('design', link.design)
  return `/p/${link.id}?${query}`
}

/**
 * Reads a short link, with its origin or without, and null for anything else.
 * A link missing its key or its prices is not one: the prices are what the
 * invoice is checked against, so they may not be left out.
 */
export function shortPaymentLink(raw: string): ShortPaymentLink | null {
  const text = raw.trim()
  if (!/^(https?:\/\/|\/p\/)/i.test(text)) return null
  let url: URL
  try {
    url = new URL(text, 'https://link.invalid')
  } catch {
    return null
  }
  const id = /^\/p\/([1-9A-HJ-NP-Za-km-z]{32,44})\/?$/.exec(url.pathname)?.[1]
  const key = url.searchParams.get('k')
  if (!id || !key) return null

  const prices: ShortPaymentLink['prices'] = {}
  for (const currency of LINK_CURRENCIES) {
    const values = url.searchParams.getAll(currency)
    if (!values.length) continue
    const amount = Number(values[0])
    if (values.length > 1 || !/^[1-9]\d*$/.test(values[0]!) || !Number.isSafeInteger(amount)) {
      return null
    }
    prices[currency] = amount
  }
  if (!Object.keys(prices).length) return null

  const fiat = url.searchParams.get('fiat')
  return {
    id,
    key,
    prices,
    fiat: fiat === 'usd' || fiat === 'eur' ? fiat : undefined,
    design: url.searchParams.get('design') ?? undefined
  }
}

/**
 * The shared link opens the checkout, so any phone camera (or chat app) lands
 * on a page that can take the payment. It names the invoice and its prices; the
 * page reads the rest from the API. An invoice from before the API kept a copy
 * has no key, and still rides whole in the path as a token.
 */
export function paymentLinkPath(payload: string): string {
  try {
    const invoice = JSON.parse(payload) as PaymentQrPayload
    if (invoice.id && invoice.key) {
      return shortLinkPath({
        id: invoice.id,
        key: invoice.key,
        prices: Object.fromEntries(
          paymentOptions(invoice).map(option => [option.currency, option.amount])
        ),
        fiat: invoice.currency ?? undefined,
        design: invoice.design
      })
    }
  } catch {
    // Not an invoice's JSON: the token below says so when it is opened.
  }
  return `/p/${encodePaymentToken(payload)}`
}

export function paymentUrl(payload: string): string {
  return `${window.location.origin}${paymentLinkPath(payload)}`
}

/**
 * The id of a shop's permanent code, when the text is one — the code the seller
 * prints once and leaves on the counter.
 *
 * Its link *is* the code: opening it asks the API for this visit's invoice, so
 * the text holds no amount and no invoice at all. That is why this is separate
 * from `parseQrPayload` — reading it as an invoice fails every check, which is
 * what made a printed permanent code look unreadable to the scanner.
 *
 * The printed link is `<origin>/r/<id>`; a bare `/r/<id>` works too, so a code
 * read by another scanner app or pasted by hand lands the same way.
 */
export function reusableCodeId(raw: string): string | null {
  return linkedId(raw, 'r')
}

/**
 * The id of a shop, when the text is the code that opens its menu — the one on
 * the shop's own page, printed for a counter or a window. It names the shop and
 * nothing else: the buyer picks from the menu, so the scanner opens the menu
 * rather than looking for an invoice in it.
 *
 * The printed link is `<origin>/s/<id>`; a bare `/s/<id>` works too.
 */
export function shopMenuId(raw: string): string | null {
  return linkedId(raw, 's')
}

/** The id in a `<origin>/<prefix>/<id>` link or a bare `/<prefix>/<id>` path. */
function linkedId(raw: string, prefix: 'r' | 's'): string | null {
  const text = raw.trim()
  if (!text) return null
  let path = text
  if (/^https?:\/\//i.test(text)) {
    try {
      path = new URL(text).pathname
    } catch {
      return null
    }
  }
  const match = new RegExp(`(?:^|/)${prefix}/([A-Za-z0-9_-]+)/?$`).exec(path)
  return match?.[1] ?? null
}

/**
 * The short reference both sides of a payment can say out loud: the first eight
 * characters of the payment address, uppercased so a code read aloud or typed
 * back never fails on case. The address is in the seller's transaction list and
 * in the buyer's own code, so the two sides compute the same string without
 * asking the API for it.
 *
 * Base58 leaves out 0, O, I and l already; folding the case costs a little room
 * (58^8 becomes roughly 33^8) and buys a code that survives being spoken.
 */
export function referenceCode(id: string): string {
  return id.slice(0, 8).toUpperCase()
}

/**
 * Base64url without padding, so the invoice fits in one URL path segment.
 * The API decodes the same token back into the invoice.
 */
export function encodePaymentToken(payload: string): string {
  let binary = ''
  for (const byte of new TextEncoder().encode(payload)) {
    binary += String.fromCharCode(byte)
  }
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '')
}

export function decodePaymentToken(token: string): string {
  const base64 = token.replace(/-/g, '+').replace(/_/g, '/')
  const padded = base64.padEnd(base64.length + ((4 - (base64.length % 4)) % 4), '=')
  const binary = atob(padded)
  return new TextDecoder().decode(Uint8Array.from(binary, char => char.charCodeAt(0)))
}

/**
 * Reduces every accepted form of a payment code — raw JSON, `/p/<token>`, the
 * legacy `?p=` link, a `solana:` request or a bare token — to the JSON the
 * invoice is made of. The QR re-encodes this, so it must be the invoice text
 * itself and never the link it was read from.
 */
export function unwrapQrText(raw: string): string {
  let text = raw.trim()
  // Unwrap a wallet code first: a Solana Pay transaction request carries the
  // same invoice, base64url-encoded in its path.
  if (/^solana:/i.test(text)) {
    try {
      const token = new URL(text.slice(text.indexOf(':') + 1)).pathname
        .split('/')
        .filter(Boolean)
        .pop()
      if (!token) throw new Error()
      text = decodePaymentToken(token)
    } catch {
      throw new Error(appT('errors.unreadableSolanaCode'))
    }
  } else if (/^https?:\/\//i.test(text)) {
    // Unwrap a scanned link; a pasted raw JSON payload still works.
    try {
      const url = new URL(text)
      const embedded = url.searchParams.get('p')
      if (embedded) {
        text = embedded
      } else {
        // `/p/<token>` carries the whole invoice in its last path segment.
        const token = url.pathname.split('/').filter(Boolean).pop()
        if (token && !text.startsWith('{')) text = decodePaymentToken(token)
      }
    } catch {
      // Fall through: the JSON error below explains it to the buyer.
    }
  } else if (!text.startsWith('{')) {
    // A bare token is the same invoice in its URL-safe form, so the short
    // link can be pasted without its origin.
    try {
      const decoded = decodePaymentToken(text)
      if (decoded.startsWith('{')) text = decoded
    } catch {
      // Leave it as-is: the JSON error below explains the problem.
    }
  }
  return text
}

export function parseQrPayload(raw: string): PaymentQrPayload {
  const text = unwrapQrText(raw)

  let parsed: PaymentQrPayload
  try {
    parsed = JSON.parse(text) as PaymentQrPayload
  } catch {
    // JSON.parse's own message ("Unexpected token …") means nothing to buyers.
    throw new Error(appT('errors.notPaymentCode'))
  }
  if (parsed?.v !== 1 || !parsed.id || !parsed.seller || !parsed.reference) {
    throw new Error(appT('errors.notOurCode'))
  }
  return parsed
}

/**
 * Every way an invoice can be paid. A code made before currencies existed
 * carries one SOL price and one address, so it reads as a single option and
 * everything downstream only ever deals with options.
 */
export function paymentOptions(payload: PaymentQrPayload): PaymentOption[] {
  if (payload.options?.length) return payload.options
  return [
    {
      currency: 'sol',
      mint: '',
      decimals: 9,
      amount: payload.amount_lamports,
      payment_pda: payload.id
    }
  ]
}

/** `0.05`, `539.10`, `5` — a token amount for display, rounded to two decimals. */
export function formatTokenAmount(amount: number, decimals: number): string {
  return formatRoundedAmount(amount / 10 ** decimals)
}

/**
 * The exact token amount, with every decimal and no trailing zeros.
 *
 * Use this for editable fields that must round-trip without losing precision.
 */
export function formatTokenAmountExact(amount: number, decimals: number): string {
  const whole = Math.floor(amount / 10 ** decimals)
  const fraction = String(amount % 10 ** decimals).padStart(decimals, '0').replace(/0+$/, '')
  return fraction ? `${whole}.${fraction}` : String(whole)
}

/**
 * What a buyer is asked to pay: every digit that is charged, never rounded,
 * with at least two decimals on a fraction (`4.50`, `0.048`).
 */
export function formatPriceAmount(amount: number, decimals: number): string {
  const [whole, fraction] = formatTokenAmountExact(amount, decimals).split('.')
  return fraction ? `${whole}.${fraction.padEnd(2, '0')}` : whole!
}

/** Nine for SOL, six for the stablecoins — the decimals each one counts in. */
export function currencyDecimals(currency: SupportedCurrency): number {
  return currency === 'sol' ? 9 : 6
}

export function currencySymbol(currency: SupportedCurrency): string {
  if (currency === 'usdc') return 'USDC'
  if (currency === 'eurc') return 'EURC'
  return 'SOL'
}

/** A lamport amount in SOL for display, rounded to two decimals. */
export function lamportsToSol(lamports: number): string {
  return formatRoundedAmount(lamports / 1_000_000_000)
}

/** The exact lamport amount in SOL, for editable fields. */
export function lamportsToSolExact(lamports: number): string {
  return (lamports / 1_000_000_000).toFixed(9).replace(/\.?0+$/, '')
}

export function solToLamports(sol: number): number {
  return Math.round(sol * 1_000_000_000)
}

export function statusLabel(status: PaymentStatus): string {
  if (status === 'settled') return appT('status.paid')
  if (status === 'expired') return appT('status.expired')
  if (status === 'refunded') return appT('status.refunded')
  // Unpaid invoices have no account at all: settlement creates the invoice
  // account and its receipt together, so `pending` and the old `missing` both
  // mean "nobody has paid this yet".
  return appT('status.awaitingPayment')
}

/** Plain-language network name; devnet/mainnet are jargon to buyers. */
export function networkLabel(cluster: string): string {
  if (cluster === 'localnet') return appT('network.localnet')
  if (cluster === 'devnet') return appT('network.devnet')
  if (cluster === 'testnet') return appT('network.testnet')
  if (cluster === 'mainnet' || cluster === 'mainnet-beta') return appT('network.mainnet')
  return cluster
}

/** `price - percent`, rounded down — the same math the API applies. */
export function discountedLamports(priceLamports: number, percentOff: number): number {
  const percent = Math.min(Math.max(Math.trunc(percentOff), 0), 99)
  return Math.floor((priceLamports * (100 - percent)) / 100)
}

const REUSABLE_LINKS_CACHE = 'codes:'

/** Where one shop's permanent codes keep their last answer. */
export function reusableLinksKey(shopId = ''): string {
  return `${REUSABLE_LINKS_CACHE}${shopId}`
}

/** Thin wrapper around the Axum API. */
export function usePaymentApi() {
  const config = useRuntimeConfig()
  const base = config.public.apiBase

  async function createPayment(body: CreatePaymentInput): Promise<CreatePaymentResponse> {
    return await $fetch(`${base}/api/payments`, {
      method: 'POST',
      body,
      headers: authHeaders()
    })
  }

  /**
   * Stores an offer the account can be paid for again and again. The offer is
   * all that is made here; the invoices come one per visitor.
   */
  async function createReusableLink(body: CreateReusableLinkInput): Promise<ReusableLink> {
    const created: ReusableLink = await $fetch(`${base}/api/reusable`, {
      method: 'POST',
      body,
      headers: authHeaders()
    })
    dropAccountCache(REUSABLE_LINKS_CACHE)
    return created
  }

  /**
   * The account's own reusable codes, narrowed to one shop's when a shop page
   * asks: the codes standing on its counter, so one can be printed again rather
   * than made a second time.
   */
  async function listReusableLinks(shopId?: string): Promise<ReusableLink[]> {
    const query = shopId ? `?shop_id=${encodeURIComponent(shopId)}` : ''
    return await readThroughAccountCache(reusableLinksKey(shopId), () =>
      $fetch(`${base}/api/reusable${query}`, { headers: authHeaders() })
    )
  }

  /** Deletes one of the account's reusable codes, so its link stops working. */
  async function deleteReusableLink(id: string): Promise<{ ok: boolean }> {
    const deleted: { ok: boolean } = await $fetch(`${base}/api/reusable/${encodeURIComponent(id)}`, {
      method: 'DELETE',
      headers: authHeaders()
    })
    patchAccountCache<ReusableLink[]>(REUSABLE_LINKS_CACHE, links => links.filter(link => link.id !== id))
    return deleted
  }

  /** This visit's own invoice for a reusable code. The buyer needs no account. */
  async function reusableInvoice(id: string): Promise<CreatePaymentResponse> {
    return await $fetch(`${base}/api/reusable/${encodeURIComponent(id)}/invoice`, {
      method: 'POST'
    })
  }

  async function getPayment(
    id: string,
    params: { cluster: string, endpoint?: string }
  ): Promise<PaymentRecord> {
    return await $fetch(`${base}/api/payments/${id}`, { params })
  }

  /** The invoice behind a short link. Check it with `resolvePaymentCode`. */
  async function paymentCode(id: string, key: string): Promise<{ qrPayload: string }> {
    return await $fetch(`${base}/api/payments/${encodeURIComponent(id)}/code`, { params: { key } })
  }

  /** Many payment addresses in one round trip — used by the seller screen. */
  async function watchPayments(
    pdas: string[],
    params: { cluster: string, endpoint?: string }
  ): Promise<PaymentRecord[]> {
    return await $fetch(`${base}/api/payments/watch`, {
      method: 'POST',
      body: { pdas, ...params }
    })
  }

  async function listDiscounts(): Promise<DiscountCode[]> {
    return await $fetch(`${base}/api/discounts`, { headers: authHeaders() })
  }

  async function createDiscount(body: {
    code: string
    percent_off: number
  }): Promise<DiscountCode> {
    return await $fetch(`${base}/api/discounts`, {
      method: 'POST',
      body,
      headers: authHeaders()
    })
  }

  async function deleteDiscount(id: string): Promise<{ ok: boolean }> {
    return await $fetch(`${base}/api/discounts/${id}`, {
      method: 'DELETE',
      headers: authHeaders()
    })
  }

  /** Prices an invoice with a code — what the buyer's screen shows. */
  async function validateDiscount(
    body: ValidateDiscountInput
  ): Promise<DiscountPreview> {
    return await $fetch(`${base}/api/discounts/validate`, {
      method: 'POST',
      body,
      headers: authHeaders()
    })
  }

  /**
   * Records that a buyer spent a code, once the invoice they paid has settled.
   * Only the seller's own session may: the API reads the buyer off the
   * settlement, and a stranger must not be able to burn someone else's code.
   */
  async function recordDiscountUse(body: {
    code: string
    seller: string
    invoice: string
  }): Promise<{ recorded: boolean }> {
    return await $fetch(`${base}/api/discounts/use`, {
      method: 'POST',
      body,
      headers: authHeaders()
    })
  }

  /**
   * Whether the relayer will pay this payment's network fee and its two record
   * rents. Every wallet payment — SOL or token — asks: the platform pays those
   * and the seller's proceeds repay them (`docs/payment-costs.md`), so the
   * buyer pays the price and needs no SOL of their own.
   */
  async function getSponsor(wallet?: string): Promise<SponsorInfo> {
    // The wallet names whose daily allowance this is: a buyer without an account
    // has the same cap, counted against the address that signs.
    const query = wallet ? `?wallet=${encodeURIComponent(wallet)}` : ''
    return await $fetch(`${base}/api/sponsor${query}`, { headers: authHeaders() })
  }

  /**
   * Asks the relayer to build this invoice's settle and sign it as fee payer.
   * The wallet signs what comes back — a transaction complete except for the
   * buyer's signature, which it can simulate and preview as the price.
   */
  async function sponsorPrepare(body: SponsoredSettleFields): Promise<SponsoredPrepared> {
    return await $fetch(`${base}/api/sponsor/prepare`, {
      method: 'POST',
      body,
      headers: authHeaders()
    })
  }

  /**
   * Hands the prepared transaction back with the buyer's signature on it. The
   * relayer sends it only if it is byte for byte the one it signed for these
   * same fields.
   */
  async function sponsorSettle(
    body: SponsoredSettleInput
  ): Promise<{ signature: string }> {
    return await $fetch(`${base}/api/sponsor/settle`, {
      method: 'POST',
      body,
      headers: authHeaders()
    })
  }

  /**
   * Asks the relayer to build this allowance's transaction and sign it as fee
   * payer. The wallet signs what comes back, and the page sends it back to
   * `sponsorSettleBudget` unchanged — the deposit is still the buyer's own.
   */
  async function sponsorPrepareBudget(
    body: SponsoredBudgetFields
  ): Promise<SponsoredPrepared> {
    return await $fetch(`${base}/api/sponsor/budget/prepare`, {
      method: 'POST',
      body,
      headers: authHeaders()
    })
  }

  /**
   * Hands the prepared allowance back with the buyer's signature on it. The
   * relayer sends it only if it is byte for byte the one it signed for these
   * same fields.
   */
  async function sponsorSettleBudget(
    body: SponsoredBudgetInput
  ): Promise<{ signature: string }> {
    return await $fetch(`${base}/api/sponsor/budget/settle`, {
      method: 'POST',
      body,
      headers: authHeaders()
    })
  }

  /**
   * Asks the relayer to build this allowance's close and sign it as fee payer,
   * so reclaiming the deposit costs the buyer no network fee. The wallet signs
   * what comes back, and the page sends it back unchanged.
   */
  async function sponsorPrepareBudgetClose(
    body: SponsoredCloseFields
  ): Promise<SponsoredPrepared> {
    return await $fetch(`${base}/api/sponsor/budget/close/prepare`, {
      method: 'POST',
      body,
      headers: authHeaders()
    })
  }

  /**
   * Hands the prepared close back with the buyer's signature on it. The relayer
   * sends it only if it is byte for byte the one it signed for these fields.
   */
  async function sponsorSettleBudgetClose(
    body: SponsoredCloseInput
  ): Promise<{ signature: string }> {
    return await $fetch(`${base}/api/sponsor/budget/close/settle`, {
      method: 'POST',
      body,
      headers: authHeaders()
    })
  }

  /**
   * The fee policy, the mint addresses and the cluster's rent minimums in one
   * cached answer. A quote reads this instead of the config account and six rent
   * reads of its own: the API keeps it for a minute and shares it with every
   * tab, and the CDN keeps it for another.
   */
  async function getConfig(cluster?: string): Promise<ConfigResponse> {
    const query = cluster ? `?cluster=${encodeURIComponent(cluster)}` : ''
    return await $fetch(`${base}/api/config${query}`)
  }

  return {
    getConfig,
    createPayment,
    createReusableLink,
    listReusableLinks,
    deleteReusableLink,
    reusableInvoice,
    getPayment,
    paymentCode,
    getSponsor,
    sponsorPrepare,
    sponsorSettle,
    sponsorPrepareBudget,
    sponsorSettleBudget,
    sponsorPrepareBudgetClose,
    sponsorSettleBudgetClose,
    watchPayments,
    listDiscounts,
    createDiscount,
    deleteDiscount,
    validateDiscount,
    recordDiscountUse
  }
}
