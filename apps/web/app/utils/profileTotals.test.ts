import { describe, expect, it } from 'vitest'
import type { HistoryTotals } from '~/utils/transactionsPage'
import type { SolRates } from '~/composables/useFiat'
import { fiatOf, flowFromTotals } from './profileTotals'

const rates: SolRates = { usd: 200, eur: 100, at: '2026-11-23T00:00:00Z' }

/** The whole-history sums the API sends, with nothing in them unless asked. */
function totals(overrides: Partial<HistoryTotals> = {}): HistoryTotals {
  const coins = () => ({ sol: 0, usdc: 0, eurc: 0 })
  return { received: coins(), fees: coins(), spent: coins(), ...overrides }
}

describe('flowFromTotals', () => {
  it('shows the sums it was given, per coin', () => {
    const flow = flowFromTotals(
      totals({
        received: { sol: 500_000_000, usdc: 0, eurc: 3_000_000 },
        spent: { sol: 2_000_000_000, usdc: 5_000_000, eurc: 0 },
        fees: { sol: 10_000, usdc: 0, eurc: 0 }
      }),
      rates,
      'usd'
    )

    expect(flow.received.coins.sol).toBe(500_000_000)
    expect(flow.received.coins.eurc).toBe(3_000_000)
    expect(flow.spent.coins.usdc).toBe(5_000_000)
    expect(flow.fees.sol).toBe(10_000)
    expect(flow.net.coins.sol).toBe(-1_500_000_000)
  })

  it('prices both sides in the display currency and nets them', () => {
    const flow = flowFromTotals(
      totals({
        received: { sol: 1_000_000_000, usdc: 0, eurc: 0 },
        spent: { sol: 250_000_000, usdc: 0, eurc: 0 }
      }),
      rates,
      'usd'
    )

    // 1 SOL in at 200 USD, 0.25 SOL out at the same rate.
    expect(flow.received.fiat).toBe(200)
    expect(flow.spent.fiat).toBe(50)
    expect(flow.net.fiat).toBe(150)
  })

  it('keeps the coins when a rate is missing but drops the money figure', () => {
    const flow = flowFromTotals(
      totals({ spent: { sol: 1_000_000_000, usdc: 0, eurc: 0 } }),
      null,
      'usd'
    )

    expect(flow.spent.coins.sol).toBe(1_000_000_000)
    expect(flow.spent.fiat).toBeNull()
    expect(flow.net.fiat).toBeNull()
  })
})

describe('fiatOf', () => {
  it('is zero, not unknown, for a side with nothing in it', () => {
    expect(fiatOf({ sol: 0, usdc: 0, eurc: 0 }, null, 'usd')).toBe(0)
  })

  it('prices a euro balance in dollars through the SOL rate', () => {
    // EUR/USD is rates.usd / rates.eur, so 2 EURC is 4 USD here.
    expect(fiatOf({ sol: 0, usdc: 0, eurc: 2_000_000 }, rates, 'usd')).toBe(4)
  })
})
