/**
 * A payment history as the API pages it, and as a card holds it once read:
 * the profile's own history and a shop's both use these.
 */

export interface MyTransaction {
  id: string
  direction: 'sent' | 'received'
  counterparty: string
  /** `sol`, `usdc` or `eurc`: the currency the invoice was paid in. */
  currency: 'sol' | 'usdc' | 'eurc'
  /** The amount in `currency`'s base units; lamports are zero on a token invoice. */
  amount: number
  decimals: number
  amount_lamports: number
  memo: string
  /** What the invoice was called and what it was for; empty when the app has
   *  no record of it, which the chain itself never has. */
  name: string
  description: string
  /** Whether the invoice was made in one of the seller's shops — priced from its
   *  products, or opened by one of its reusable codes — so the seller's history
   *  can show or hide those payments. */
  from_shop?: boolean
  /** The shop this payment belongs to; the refund button is only offered when
   *  it is set. */
  shop_id?: string | null
  /** The buyer's own 1 to 5 star rating of the shop, once rated. */
  rating?: number | null
  /** The receipt lines the invoice was priced from in the seller's shop, when
   *  it has any; empty for a hand-priced invoice. */
  items?: { name: string, quantity: number, amount_lamports: number }[]
  /** `refunded` marks a fully refunded payment; a partial refund keeps
   *  `settled` and carries `refunded_amount`. */
  status: 'pending' | 'settled' | 'missing' | 'expired' | 'refunded'
  /** How much of the payment the seller refunded, in base units. */
  refunded_amount?: number
  /** When the latest refund was recorded, unix seconds; null when none was. */
  refunded_at_unix?: number | null
  created_at_unix: number
  settled_at_unix: number
  /** What the settlement charged the seller, in `amount`'s base units, as the
   *  program logged it; null when unknown (unsettled, or stored before the fee
   *  was kept), and the detail sheet then shows an estimate. */
  fee?: number | null
  /** What the seller actually kept, in the same units, as the program logged it:
   *  the price less the fee and, on SOL, less the receipt's rent. Null where the
   *  fee is, and `sellerProceedsOf` then falls back to the price less the fee. */
  seller_proceeds?: number | null
}

/** One figure per coin this app settles in, in that coin's base units. */
export interface FlowCoins {
  sol: number
  usdc: number
  eurc: number
}

/** What a whole history's settled payments add up to. */
export interface HistoryTotals {
  /** What the wallet kept from the payments it received, fees already off. */
  received: FlowCoins
  /** What those payments took: the fee, and on SOL the receipt's rent. */
  fees: FlowCoins
  /** What the wallet paid out. */
  spent: FlowCoins
}

/**
 * One page as the API answers it. The count and the figures describe the whole
 * history and are answered for the first page only, so they are null past it.
 */
export interface TransactionsPage {
  wallet: string
  items: MyTransaction[]
  total: number | null
  totals?: HistoryTotals | null
  cluster: string
}

/**
 * A history as a card holds it: every row read so far, with the count and the
 * figures its first page carried. Both are plain values, so a card never has to
 * guess what a missing one meant.
 */
export interface TransactionsResponse {
  wallet: string
  items: MyTransaction[]
  /** How many payments the history holds, across every page. */
  total: number
  /** What the whole history adds up to, in base units per coin. */
  totals: HistoryTotals
  cluster: string
}

/** The start of every kept first page's key (`accountCache.ts`). */
export const HISTORY_CACHE = 'history:'

/**
 * The page size both histories ask for, so two reads are one screen apart.
 * Ten rows fill one screen without burying the rest of the page; "load more"
 * asks for the next ten.
 */
export const TRANSACTIONS_PAGE = 10

/**
 * The page sizes the filters popover offers. Kept with the default so the
 * reader's saved choice can be checked against the same list.
 */
export const TRANSACTIONS_PAGE_SIZES: readonly number[] = [10, 25, 50]

export function isTransactionsPageSize(value: unknown): value is number {
  return typeof value === 'number' && TRANSACTIONS_PAGE_SIZES.includes(value)
}

/** Every figure at zero: a history with nothing in it yet. */
export function emptyTotals(): HistoryTotals {
  const coins = () => ({ sol: 0, usdc: 0, eurc: 0 })
  return { received: coins(), fees: coins(), spent: coins() }
}

/**
 * Adds one page to the history already read. Only the rows grow: the count and
 * the figures come from the first page, because the API reads them there and a
 * "load more" is one read of rows. So the count always matches the figures, and
 * both describe the whole history rather than the page on screen.
 */
export function addTransactionsPage(
  current: TransactionsResponse | null,
  page: TransactionsPage
): TransactionsResponse {
  return {
    wallet: page.wallet,
    cluster: page.cluster,
    items: current ? [...current.items, ...page.items] : page.items,
    total: page.total ?? current?.total ?? 0,
    totals: page.totals ?? current?.totals ?? emptyTotals()
  }
}
