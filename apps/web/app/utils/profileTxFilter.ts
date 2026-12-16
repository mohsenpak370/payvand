import type { MyTransaction } from '~/utils/transactionsPage'
import type { FiatCurrency, SolRates } from '~/composables/useFiat'
import { fiatValueOf } from '~/composables/useFiat'
import { referenceCode } from '~/composables/usePaymentApi'

/**
 * Finding and ordering the payments in a wallet's history.
 *
 * The card owns the controls; this file owns what they mean, so the rules can be
 * read and tested without mounting a page — a filter that quietly drops a
 * payment is the kind of bug nobody notices in a screenshot.
 */

export type TxSort = 'newest' | 'amount-desc' | 'amount-asc'

/** `all`, or the one coin the list is narrowed to. */
export type TxCoin = 'all' | 'sol' | 'usdc' | 'eurc'

export interface TxFilters {
  /** The reference code, or the start of a payment address, as typed. */
  query: string
  /** Unix seconds, inclusive; `null` leaves that side open. */
  from: number | null
  to: number | null
  coin: TxCoin
  /** Leave out the payments that were made in one of the seller's shops. */
  hideShopPayments: boolean
}

export function filterTransactions(items: MyTransaction[], filters: TxFilters): MyTransaction[] {
  const query = filters.query.trim().toUpperCase()
  return items.filter((item) => {
    // A code is matched on the whole string, not by prefix: a customer reading
    // eight characters out does not guarantee they are the first eight. A
    // longer paste is a payment address, so it is matched as one.
    if (query && !referenceCode(item.id).includes(query) && !item.id.toUpperCase().startsWith(query)) {
      return false
    }
    // An invoice that is still unpaid has no settle time; the day it was
    // created is the only date it has.
    const at = item.settled_at_unix || item.created_at_unix
    if (filters.from !== null && at < filters.from) return false
    if (filters.to !== null && at > filters.to) return false
    if (filters.coin !== 'all' && item.currency !== filters.coin) return false
    if (filters.hideShopPayments && item.from_shop) return false
    return true
  })
}

/**
 * What one payment is worth in the money the person reads prices in — the only
 * figure that can order SOL against USDC against EURC. A payment whose rate is
 * unknown is worth 0 here: it keeps its place at the bottom rather than being
 * ranked by a number nobody can check.
 */
export function fiatSortValue(
  rates: SolRates | null | undefined,
  display: FiatCurrency
): (item: MyTransaction) => number {
  return item => fiatValueOf(item.currency, item.amount, rates, display) ?? 0
}

/**
 * The list in the order asked for. `newest` is the order the API sends, and it
 * is the tie-breaker for equal amounts, so the list never shuffles between two
 * loads of the same rows.
 */
export function sortTransactions(
  items: MyTransaction[],
  sort: TxSort,
  amountOf: (item: MyTransaction) => number
): MyTransaction[] {
  if (sort === 'newest') return items
  const direction = sort === 'amount-desc' ? -1 : 1
  return [...items].sort((a, b) => direction * (amountOf(a) - amountOf(b)))
}
