import { describe, expect, it } from 'vitest'
import type { MyTransaction } from '~/utils/transactionsPage'
import type { SolRates } from '~/composables/useFiat'
import { fiatSortValue, filterTransactions, sortTransactions } from './profileTxFilter'

const rates: SolRates = { usd: 200, eur: 100, at: '2026-11-29T00:00:00Z' }

function item(overrides: Partial<MyTransaction>): MyTransaction {
  return {
    id: 'invoice',
    direction: 'received',
    counterparty: 'counterparty',
    currency: 'sol',
    amount: 1_000_000_000,
    decimals: 9,
    amount_lamports: 1_000_000_000,
    memo: '',
    name: '',
    description: '',
    status: 'settled',
    created_at_unix: 1_700_000_000,
    settled_at_unix: 1_700_000_100,
    ...overrides
  }
}

const none: Parameters<typeof filterTransactions>[1] = {
  query: '',
  from: null,
  to: null,
  coin: 'all',
  hideShopPayments: false
}

describe('filterTransactions', () => {
  const rows = [
    item({ id: 'AAAA1111BBBB2222', settled_at_unix: 1_700_000_100 }),
    item({ id: 'CCCC3333DDDD4444', currency: 'usdc', decimals: 6, amount: 5_000_000, settled_at_unix: 1_700_000_200 }),
    item({ id: 'EEEE5555FFFF6666', currency: 'eurc', decimals: 6, amount: 3_000_000, settled_at_unix: 1_700_000_300, from_shop: true }),
    item({ id: 'GGGG7777HHHH8888', status: 'pending', settled_at_unix: 0, created_at_unix: 1_700_000_400 })
  ]

  it('keeps everything with nothing asked', () => {
    expect(filterTransactions(rows, none)).toHaveLength(4)
  })

  it('matches a code anywhere in the reference, or a pasted address from its start', () => {
    expect(filterTransactions(rows, { ...none, query: '3333' }).map(row => row.id)).toEqual(['CCCC3333DDDD4444'])
    expect(filterTransactions(rows, { ...none, query: ' eeee ' }).map(row => row.id)).toEqual(['EEEE5555FFFF6666'])
    expect(filterTransactions(rows, { ...none, query: 'nothing' })).toEqual([])
  })

  it('narrows to one coin', () => {
    expect(filterTransactions(rows, { ...none, coin: 'usdc' }).map(row => row.id)).toEqual(['CCCC3333DDDD4444'])
    expect(filterTransactions(rows, { ...none, coin: 'sol' }).map(row => row.id)).toEqual(['AAAA1111BBBB2222', 'GGGG7777HHHH8888'])
  })

  it('leaves out the payments made in a shop when asked to', () => {
    expect(filterTransactions(rows, { ...none, hideShopPayments: true }).map(row => row.id)).toEqual([
      'AAAA1111BBBB2222',
      'CCCC3333DDDD4444',
      'GGGG7777HHHH8888'
    ])
  })

  it('filters by the day a payment settled, or the day an unpaid one was made', () => {
    const from = Math.floor(new Date('2023-11-14T00:00:00Z').getTime() / 1000)
    const to = Math.floor(new Date('2023-11-14T23:59:59Z').getTime() / 1000)

    const sameDay = filterTransactions(rows, { ...none, from, to })
    expect(sameDay.map(row => row.id)).toEqual([
      'AAAA1111BBBB2222',
      'CCCC3333DDDD4444',
      'EEEE5555FFFF6666',
      'GGGG7777HHHH8888'
    ])

    // The pending invoice has no settle time, so only its creation day can place it.
    const created = filterTransactions(rows, { ...none, from: 1_700_000_400, to: 1_700_000_400 })
    expect(created.map(row => row.id)).toEqual(['GGGG7777HHHH8888'])
  })

  it('applies the filters together', () => {
    const kept = filterTransactions(rows, { ...none, coin: 'eurc', hideShopPayments: false, query: '5555' })
    expect(kept.map(row => row.id)).toEqual(['EEEE5555FFFF6666'])
    expect(filterTransactions(rows, { ...none, coin: 'eurc', hideShopPayments: true, query: '5555' })).toEqual([])
  })
})

describe('sortTransactions', () => {
  const rows = [
    item({ id: 'small', amount: 500_000_000, amount_lamports: 500_000_000 }),
    item({ id: 'big', amount: 5_000_000_000, amount_lamports: 5_000_000_000 }),
    item({ id: 'dollars', currency: 'usdc', decimals: 6, amount: 40_000_000, amount_lamports: 0 })
  ]
  const value = fiatSortValue(rates, 'usd')

  it('orders by what the payment was worth, across coins', () => {
    // 0.5 SOL = $100, 5 SOL = $1000, 40 USDC = $40.
    expect(sortTransactions(rows, 'amount-desc', value).map(row => row.id)).toEqual(['big', 'small', 'dollars'])
    expect(sortTransactions(rows, 'amount-asc', value).map(row => row.id)).toEqual(['dollars', 'small', 'big'])
  })

  it('leaves the order alone for "newest", which is how the API sends it', () => {
    expect(sortTransactions(rows, 'newest', value)).toBe(rows)
  })

  it('does not reorder the list it was given', () => {
    const before = rows.map(row => row.id)
    sortTransactions(rows, 'amount-asc', value)
    expect(rows.map(row => row.id)).toEqual(before)
  })

  it('keeps a payment with no known rate out of the ranking instead of guessing', () => {
    const noRates = fiatSortValue(null, 'usd')
    expect(noRates(rows[0]!)).toBe(0)
    // USDC is dollars: it needs no rate at all.
    expect(noRates(rows[2]!)).toBe(40)
    expect(noRates(rows[1]!)).toBe(0)
  })

  it('orders the two stablecoins by the rate it has, not by their mint', () => {
    const euros = item({ id: 'euros', currency: 'eurc', decimals: 6, amount: 10_000_000, amount_lamports: 0 })
    // €10 at 100/200 of the dollar rate is $20, more than 15 dollars.
    const dollars = item({ id: 'fifteen', currency: 'usdc', decimals: 6, amount: 15_000_000, amount_lamports: 0 })
    expect(sortTransactions([dollars, euros], 'amount-desc', value).map(row => row.id)).toEqual(['euros', 'fifteen'])
  })
})
