import type { HistoryTotals, MyTransaction } from '~/utils/transactionsPage'
import type { FiatCurrency, SolRates } from '~/composables/useFiat'
import { fiatValueOf } from '~/composables/useFiat'

/**
 * What left and what arrived, in the three currencies the app settles in, with
 * one figure in the money the person reads prices in.
 *
 * The sums come from the API, which adds up the whole history: a payment this
 * wallet received counts what it kept, a payment it made counts what it paid,
 * and an invoice nobody paid counts nothing.
 */

export type FlowCurrency = 'sol' | 'usdc' | 'eurc'

/** Base units per coin: lamports for SOL, six-decimal units for the stables. */
export interface CoinTotals {
  sol: number
  usdc: number
  eurc: number
}

export interface FlowSide {
  coins: CoinTotals
  /** The whole side in the display currency; null while a rate it needs is unknown. */
  fiat: number | null
}

export interface FlowSummary {
  spent: FlowSide
  received: FlowSide
  /** What the received payments' fees — and, on SOL, their receipts' rent — came
   *  to: the gap between the price and what the seller actually kept. */
  fees: CoinTotals
  net: FlowSide
}

/** The three figures a flow card can show, in the order it shows them. */
export type FlowFigure = 'spent' | 'received' | 'net'

export const FLOW_CURRENCIES: FlowCurrency[] = ['sol', 'usdc', 'eurc']

function emptyCoins(): CoinTotals {
  return { sol: 0, usdc: 0, eurc: 0 }
}

/**
 * Converts a set of coin totals into the display currency. A side with nothing
 * in it is worth exactly zero; a side whose rate is missing is `null`, so the
 * card shows no number rather than one that is quietly wrong.
 */
export function fiatOf(
  coins: CoinTotals,
  rates: SolRates | null | undefined,
  display: FiatCurrency
): number | null {
  let total = 0
  for (const currency of FLOW_CURRENCIES) {
    const baseUnits = coins[currency]
    if (!baseUnits) continue
    const converted = fiatValueOf(currency, baseUnits, rates, display)
    if (converted === null) return null
    total += converted
  }
  return total
}

/**
 * What a received payment actually left the seller, in its own base units.
 *
 * The settlement logs it (`seller_proceeds`), and that is the only exact
 * figure: the fee comes off the price and, on a SOL invoice, so does the
 * permanent receipt's rent, which this app cannot derive. A settlement stored
 * before that figure was kept falls back to the price less the fee it does
 * know; with no fee either, the price is all there is to show.
 */
export function sellerProceedsOf(item: MyTransaction): number {
  if (item.seller_proceeds !== null && item.seller_proceeds !== undefined) {
    return item.seller_proceeds
  }
  if (item.fee !== null && item.fee !== undefined) {
    return Math.max(0, item.amount - item.fee)
  }
  return item.amount
}

/**
 * The card's figures from the API's whole-history sums, so it describes the
 * whole record rather than the page of rows that happens to be loaded.
 */
export function flowFromTotals(
  totals: HistoryTotals,
  rates: SolRates | null | undefined,
  display: FiatCurrency
): FlowSummary {
  const spent: CoinTotals = { ...totals.spent }
  const received: CoinTotals = { ...totals.received }
  const fees: CoinTotals = { ...totals.fees }
  const net = emptyCoins()
  for (const currency of FLOW_CURRENCIES) {
    net[currency] = received[currency] - spent[currency]
  }
  const spentFiat = fiatOf(spent, rates, display)
  const receivedFiat = fiatOf(received, rates, display)
  return {
    spent: { coins: spent, fiat: spentFiat },
    received: { coins: received, fiat: receivedFiat },
    fees,
    net: {
      coins: net,
      fiat: spentFiat === null || receivedFiat === null ? null : receivedFiat - spentFiat
    }
  }
}
