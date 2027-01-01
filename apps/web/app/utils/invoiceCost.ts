import type { SupportedCurrency } from '../composables/usePaymentApi'

/**
 * The invoice's economics as arithmetic: the program's fee, the smallest amount
 * it will settle, and the split that follows from both.
 *
 * Nothing here reads a chain or a Nuxt context, so `invoiceCost.test.ts` can
 * hold these numbers against the program's own Rust (`fee_for` in `helpers.rs`,
 * the `InvoiceTooSmall` guard in `instructions/sol/settle.rs`) without a validator.
 */

/**
 * `PAYMENT_SPACE`: the temporary account an invoice is created in. The program
 * allocates only its discriminator — it is created and closed inside one
 * instruction, so it holds no fields.
 */
export const PAYMENT_SPACE = 8
/** `TOKEN_PAYMENT_SPACE`: its token counterpart, also just the discriminator. */
export const TOKEN_PAYMENT_SPACE = 8
/**
 * `PAYMENT_RECEIPT_SPACE`: the permanent marker of a settled invoice — the
 * invoice it points at plus the `settled_at` replay guard. The payment's own
 * fields are in the `PaymentSettled` event, which is why this is 48 bytes and
 * not 301.
 */
export const PAYMENT_RECEIPT_SPACE = 48
/** An SPL token account. */
export const TOKEN_ACCOUNT_SPACE = 165

/**
 * One signature plus a margin: the cluster charges 5,000 lamports per
 * signature, and the rest covers a priority fee. This is an estimate, not a
 * chain read — nothing settles differently if it is off.
 */
export const NETWORK_FEE_LAMPORTS = 10_000

/**
 * What the bank charges for one signature. The policy's `network_fee_lamports`
 * is meant to cover it, but a policy that names no network fee still costs a
 * self-sponsored payer this much and refunds nothing, so the preflight floors at
 * it rather than letting the transaction fail after the buyer approved it.
 */
export const BASE_SIGNATURE_FEE_LAMPORTS = 5_000

/**
 * `MAX_SOL_FEE_LAMPORTS`: the most a seller pays on a SOL invoice — 0.1 SOL in
 * total. A large payment pays this instead of a slice of itself that keeps
 * growing with the price; the marker's rent comes out of this ceiling.
 */
export const MAX_SOL_FEE_LAMPORTS = 100_000_000
/** `MAX_TOKEN_FEE_BASE_UNITS`: the same ceiling in a six-decimal token — 10 USDC
 * or 10 EURC. */
export const MAX_TOKEN_FEE_BASE_UNITS = 10_000_000

/**
 * The part of `Config` a quote needs: the `FeePolicy` the program settles with.
 *
 * The rate is chosen by the size of the amount and applies to the whole of it:
 * an amount at or below the currency's boundary pays `feeBpsBelow` on the whole
 * amount; one above it pays `feeBpsAbove` on the whole amount, but never less
 * than the fee at the boundary. With 100/50 bps the fee stays flat from the
 * tier to double the tier (0.001 SOL up to 0.2 SOL; 0.1 USDC/EURC up to 20),
 * then grows at 0.5% of the whole price. A token invoice whose mint is one of
 * the two named currencies also pays that currency's flat, which is the
 * marker's rent the treasury advances on the token paths. `feeMode` is the
 * `Config` field beside the policy.
 */
export interface FeePolicy {
  /** Basis points on the whole amount at or below the boundary. */
  feeBpsBelow: number
  /** Basis points on the whole amount above the boundary. */
  feeBpsAbove: number
  /** The SOL boundary, in lamports (100,000,000 = 0.1 SOL). */
  solTierLamports: number
  /** The token boundary, in base units (10,000,000 = 10 USDC). */
  tokenTierBaseUnits: number
  /** Flat on a USDC invoice, in base units: the marker's rent. */
  flatUsdcBaseUnits: number
  /** Flat on a EURC invoice, in base units. */
  flatEurcBaseUnits: number
  /** The mint `flatUsdcBaseUnits` applies to. */
  usdcMint: string
  /** The mint `flatEurcBaseUnits` applies to. */
  eurcMint: string
  /**
   * The network fee a settlement pays, in lamports: what the sponsor is repaid
   * out of the price. Optional so a policy written before the field existed
   * reads as zero.
   */
  networkFeeLamports?: number
  /** The same fee in USDC base units, priced with the flat. */
  networkFeeUsdcBaseUnits?: number
  /** The same fee in EURC base units. */
  networkFeeEurcBaseUnits?: number
  /** `buyer` charges the fee on top of the price; `seller` takes it out. */
  feeMode: 'seller' | 'buyer'
}

/** What one invoice costs the seller, the payer and the protocol. */
export interface InvoiceCosts {
  currency: SupportedCurrency
  /** The price itself, in the currency's base units. */
  amount: number
  /** Protocol fee, in the same base units. */
  fee: number
  /**
   * The permanent record's rent plus the network fee, in this currency: the
   * fixed cost the payment must cover. On SOL the marker rent is paid directly
   * out of the price, so this is only the network fee there.
   */
  recordFee: number
  /**
   * True when the record's rent is the whole fee — the payment is small enough
   * that the percentage is below it — so the screen must not label the fee with
   * a percentage it is not charging. A price below `minPayable` is refused by
   * the program instead and is not a valid floor case.
   */
  feeIsFloor: boolean
  /**
   * True when the fee is the program's ceiling — 0.1 SOL (including the marker's
   * rent), 10 USDC or 10 EURC — because the rate on this price would have been
   * more. The screen must label the fee as the maximum rather than with a
   * percentage it did not charge.
   */
  feeIsCapped: boolean
  /**
   * The policy band rate selected by this price, in basis points, before the
   * tier fee floor. Use `feePercent` for the rate shown to the seller.
   */
  feeBps: number
  /**
   * The effective fee percentage of the price, rounded to two decimals: the
   * seller's whole deduction (on SOL, fee plus marker rent) divided by amount.
   * 0.89 means 0.89%.
   */
  feePercent: number
  /** The rate on the whole price at or below the tier boundary, in basis points. */
  feeBpsBelow: number
  /** The rate on the whole price above the boundary, in basis points. */
  feeBpsAbove: number
  /** The tier boundary in the invoice's base units. */
  feeTier: number
  /** What the seller keeps, after a seller-paid fee. */
  sellerReceives: number
  /** What the buyer is charged on chain: the price, plus the fee in `buyer`. */
  payerPays: number
  /** Lamports: the invoice's rent, returned to the seller when it closes. */
  invoiceRent: number
  /**
   * Lamports: the permanent marker. A SOL seller pays for it (it comes out of
   * what the settle hands them); a token seller cannot be charged lamports, so
   * the treasury funds that one.
   */
  receiptRent: number
  /** Lamports: the network fee this path charges the seller and refunds. */
  networkFee: number
  /**
   * Lamports a sponsor must hold for this path's signature: the policy's refund
   * when it prices the network, otherwise the bank's base cost. The checkout's
   * refusal compares the wallet's balance against this, so it has to be the same
   * figure the settlement charges and refunds.
   */
  sponsorshipFee: number
  /** Lamports: the seller's token account rent, only when it has to be made. */
  sellerTokenAccountRent: number
  /**
   * The treasury has no account for this mint, so the fee has nowhere to go and
   * no invoice in the currency can settle. Proving that belongs to the caller,
   * which is the only place that reads the chain.
   */
  treasuryTokenAccountMissing: boolean
  /** The smallest amount the program accepts, in base units. */
  minPayable: number
}

/**
 * The rate and flat that apply to an amount in one currency: the boundary and
 * the flat are the program's, selected by the invoice's mint — an undefined
 * `mint` is a SOL invoice, an empty string is a token invoice without a known
 * mint (token boundary, no flat), and a token mint the policy does not name
 * pays no flat.
 */
function tierFor(
  policy: FeePolicy,
  mint?: string
): { boundary: number, bpsBelow: number, bpsAbove: number, flat: number, network: number } {
  if (mint === undefined) {
    return {
      boundary: policy.solTierLamports,
      bpsBelow: policy.feeBpsBelow,
      bpsAbove: policy.feeBpsAbove,
      flat: 0,
      network: Math.max(0, Math.trunc(policy.networkFeeLamports ?? 0))
    }
  }
  const flat = mint === policy.usdcMint
    ? policy.flatUsdcBaseUnits
    : mint === policy.eurcMint ? policy.flatEurcBaseUnits : 0
  const network = mint === policy.usdcMint
    ? policy.networkFeeUsdcBaseUnits ?? 0
    : mint === policy.eurcMint ? policy.networkFeeEurcBaseUnits ?? 0 : 0
  return {
    boundary: policy.tokenTierBaseUnits,
    bpsBelow: policy.feeBpsBelow,
    bpsAbove: policy.feeBpsAbove,
    flat,
    network: Math.max(0, Math.trunc(network))
  }
}

/**
 * The policy band rate selected by a price in this currency: the one at or
 * below the boundary, or the one above it, before the tier fee floor. This is
 * not the effective rate; `InvoiceCosts.feePercent` carries that.
 */
export function rateOn(policy: FeePolicy, amount: number, mint?: string): number {
  const { boundary, bpsBelow, bpsAbove } = tierFor(policy, mint)
  return Math.trunc(amount) <= Math.max(0, Math.trunc(boundary)) ? bpsBelow : bpsAbove
}

/**
 * `fee_for`: one rate on the whole price chosen by its band, never below the
 * fee at the boundary once past it, with the permanent record's rent as its
 * floor, ceilinged at 0.1 SOL in total (rent included) or 10 token units so a
 * large invoice pays a plausible fee rather than a multiple of the service, and
 * capped at `amount - 1` so a payment can never hand over the whole invoice.
 *
 * The floor is expressed in the currency the seller is charged in. A token
 * seller cannot be charged lamports, so the marker's rent is the currency's flat
 * and the fee is the larger of it and the rate. A SOL seller pays that rent
 * directly out of the price (`settle_payment` hands them `amount - rent - marker
 * rent - fee`), so it is taken off the rate instead; the fee then carries at
 * least the network fee. On SOL the seller's whole deduction (fee plus rent) is
 * capped at 0.1 SOL.
 *
 * The program multiplies in `u128`; the BigInt product is the same guarantee, and
 * stays exact for every amount a JavaScript number can hold.
 */
export function feeOn(
  policy: FeePolicy,
  amount: number,
  mint: string | undefined,
  receiptRent: number,
  signatures = 1
): number {
  return feeCalculation(policy, amount, mint, receiptRent, signatures).fee
}

/**
 * `feeOn`, plus whether the ceiling is what set the fee. The two answers come
 * from one calculation so the amount a screen prints and the fact it labels it
 * with can never disagree.
 */
function feeCalculation(
  policy: FeePolicy,
  amount: number,
  mint: string | undefined,
  receiptRent: number,
  signatures = 1
): { fee: number, capped: boolean } {
  // The chain holds whole base units, and a price can reach here with a
  // fraction on it (a typed amount times decimals, a percentage). Truncating
  // keeps the quote on the low side of the wire, and it keeps `BigInt` — which
  // throws on a fraction — out of a crash a buyer would see as a failed
  // payment. `NaN` and `Infinity` are not payments either.
  const units = Math.trunc(amount)
  if (!Number.isFinite(units) || units <= 0) return { fee: 0, capped: false }

  const tier = tierFor(policy, mint)
  const { boundary, bpsBelow, bpsAbove, flat } = tier
  // The policy names one signature; a sponsored settle carries two (the payer's
  // and the relayer's) and a self-sponsored one carries a single signature.
  const network = tier.network * Math.max(1, Math.trunc(signatures))
  const total = BigInt(units)
  const edge = BigInt(Math.max(0, Math.trunc(boundary)))
  const rate = total <= edge ? BigInt(bpsBelow) : BigInt(bpsAbove)
  let proportional = (total * rate) / 10_000n
  // The fee at the boundary is a floor above it, so the move across the tier
  // never lowers the fee. With 100/50 bps it stays flat until double the tier.
  if (total > edge) {
    const tierFee = (edge * BigInt(bpsBelow)) / 10_000n
    if (tierFee > proportional) proportional = tierFee
  }
  const rent = BigInt(Math.max(0, Math.trunc(receiptRent)))
  const feeNetwork = BigInt(network)
  // The floor is what the payment costs: the marker's rent plus the network fee,
  // both in this currency's units. A SOL seller pays the rent to the marker
  // through the split, so the fee only has to carry the network fee there.
  const afterRent = proportional > rent ? proportional - rent : 0n
  const floor = BigInt(Math.max(0, Math.trunc(flat))) + feeNetwork
  const fee = mint === undefined
    ? (afterRent < feeNetwork ? feeNetwork : afterRent)
    : (proportional > floor ? proportional : floor)
  // The ceiling comes first, as in the program: the rate, the rent and the flat
  // can only read the fee down from here. On SOL the ceiling covers the whole
  // seller deduction, so the marker's rent comes off it too.
  const solCeiling = BigInt(MAX_SOL_FEE_LAMPORTS)
  const ceiling = mint === undefined
    ? (solCeiling > rent ? solCeiling - rent : 0n)
    : BigInt(MAX_TOKEN_FEE_BASE_UNITS)
  const limited = fee < ceiling ? fee : ceiling
  const cap = BigInt(units - 1)
  return {
    fee: Number(limited < cap ? limited : cap),
    // Only the ceiling counts as "capped": `amount - 1` is a safety net that a
    // real policy never leans on, and calling it the maximum would mislabel it.
    capped: fee > ceiling
  }
}

/**
 * The smallest amount the program settles. On a token the floor is
 * `flat + network × signatures`: the fee must cover it and the seller must
 * receive something, so the minimum is one base unit over it (`Infinity` when
 * that floor is above the token ceiling and no price can settle). On SOL the
 * guard is `amount > rent + fee` (with `rent` the invoice and marker rent) and
 * the fee must cover the network fee; `amount - fee(amount)` never falls as the
 * amount grows, so one doubling search and a bisection find that minimum.
 * `Infinity` means no payment can settle.
 */
export function minimumPayable(
  policy: FeePolicy,
  rent: number,
  mint: string | undefined,
  receiptRent: number,
  signatures = 1
): number {
  const tier = tierFor(policy, mint)
  const network = tier.network * Math.max(1, Math.trunc(signatures))
  if (mint !== undefined) {
    const floor = Math.max(0, Math.trunc(tier.flat)) + network
    return floor <= MAX_TOKEN_FEE_BASE_UNITS ? floor + 1 : Number.POSITIVE_INFINITY
  }
  const rentFloor = Math.max(0, Math.trunc(rent))
  const settles = (amount: number) => {
    const fee = feeOn(policy, amount, mint, receiptRent, signatures)
    return amount > rentFloor + fee && fee >= network
  }
  if (settles(1)) return 1
  let high = 1
  while (high <= Number.MAX_SAFE_INTEGER && !settles(high)) {
    high = high > Number.MAX_SAFE_INTEGER / 2 ? Number.POSITIVE_INFINITY : high * 2
  }
  if (!Number.isFinite(high) || !settles(high)) return Number.POSITIVE_INFINITY
  let low = 0
  while (high - low > 1) {
    const middle = Math.floor((low + high) / 2)
    if (settles(middle)) high = middle
    else low = middle
  }
  return high
}

export interface InvoiceQuoteInput {
  policy: FeePolicy
  /** The price, in the currency's base units. */
  amount: number
  currency: SupportedCurrency
  /** The invoice's mint, which selects the token flat. Absent on SOL. */
  mint?: string
  invoiceRent: number
  receiptRent: number
  /** Lamports the payer must add because the seller has no token account yet. */
  sellerTokenAccountRent?: number
  /** Read on chain by the caller: the treasury's account for this mint. */
  treasuryTokenAccountMissing?: boolean
  /**
   * How many signatures this path's settlement carries: 2 when a relayer signs
   * as fee payer, 1 when the wallet sponsors itself or a session key pays. The
   * policy's network fee is per signature, so this is what turns it into the
   * cost of this particular payment.
   */
  signatures?: 1 | 2
}

/** The whole quote, from a policy and rents the caller already read. */
export function invoiceCosts(input: InvoiceQuoteInput): InvoiceCosts {
  const { policy } = input
  // Same rule as `feeOn`: the quote reports the amount the wire will carry.
  const amount = Number.isFinite(input.amount) ? Math.trunc(input.amount) : 0
  // A SOL invoice has no mint; a token one without a known mint still uses the
  // token boundary but matches neither currency, so it pays no flat.
  const mint = input.currency === 'sol' ? undefined : (input.mint ?? '')
  const receiptRent = Math.trunc(input.receiptRent)
  const signatures = input.signatures === 2 ? 2 : 1
  const tier = tierFor(policy, mint)
  const flat = tier.flat
  const network = tier.network * signatures
  const { fee, capped } = feeCalculation(policy, amount, mint, receiptRent, signatures)
  // The costs inside `fee`, after the `amount - 1` cap: shown apart from the
  // percentage so the seller can see both parts. On SOL the rent is not in the
  // fee (the split pays it to the marker directly), so only the network fee is.
  const floor = mint === undefined ? network : flat + network
  // The fixed cost is the floor, never a smaller amount from the `amount - 1`
  // cap: a price below it cannot pay the receipt rent and network fee at all.
  const recordFee = floor
  // The costs are the whole fee when the percentage never reached them.
  const feeIsFloor = mint === undefined ? fee === network : floor > 0 && fee <= floor
  const sellerPays = policy.feeMode === 'seller'
  // The invoice rent is a loan, not a cost: the account closes to the seller in
  // every SOL settle. The marker's rent is a cost, and on a SOL invoice it is
  // the seller's — `settle_payment` hands them `amount - rent - marker rent -
  // fee` and only returns the invoice rent on close. A token settle cannot
  // charge a seller lamports, so there the treasury funds the marker and the
  // seller keeps `amount - fee`.
  //
  // Either way the buyer pays the price: a SOL buyer advances the marker's rent
  // at `init` and is made whole through the seller's reduced proceeds.
  const markerRent = input.currency === 'sol' ? receiptRent : 0
  const netOfFee = sellerPays ? amount - fee : amount
  const totalFee = fee + markerRent
  const feePercent = amount > 0
    ? Math.round((totalFee * 10_000) / amount) / 100
    : 0
  const minPayable = minimumPayable(
    policy,
    input.currency === 'sol' ? input.invoiceRent + markerRent : 0,
    mint,
    receiptRent,
    signatures
  )

  return {
    currency: input.currency,
    amount,
    fee,
    recordFee,
    feeIsFloor,
    feeIsCapped: capped,
    feeBps: rateOn(policy, amount, mint),
    feePercent,
    feeBpsBelow: tier.bpsBelow,
    feeBpsAbove: tier.bpsAbove,
    feeTier: Math.max(0, Math.trunc(tier.boundary)),
    sellerReceives: Math.max(0, netOfFee - markerRent),
    payerPays: sellerPays ? amount : amount + fee,
    invoiceRent: input.invoiceRent,
    receiptRent: input.receiptRent,
    // The network cost this path's settlement charges the seller and refunds the
    // sponsor: the policy's per-signature figure times this settle's signatures,
    // which is exactly what the program computes. A policy that names none
    // charges none.
    networkFee: Math.max(0, Math.trunc(policy.networkFeeLamports ?? 0)) * signatures,
    // What a wallet that pays its own way has to hold for the transaction: the
    // policy's refund when it prices the network, and otherwise the bank's base
    // cost, which nothing refunds.
    sponsorshipFee:
      Math.max(
        Math.max(0, Math.trunc(policy.networkFeeLamports ?? 0)),
        BASE_SIGNATURE_FEE_LAMPORTS
      ) * signatures,
    sellerTokenAccountRent: Math.trunc(input.sellerTokenAccountRent ?? 0),
    treasuryTokenAccountMissing: input.treasuryTokenAccountMissing === true,
    minPayable
  }
}
