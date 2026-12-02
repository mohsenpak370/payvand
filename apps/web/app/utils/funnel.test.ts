import { describe, expect, it } from 'vitest'
import { cleanProps } from './funnel'

const WALLET = '3rpBzUBbZPXFKhGywCRduD3hrREDjvDtaw2Mos2yUUPx'
const INVOICE = 'A8yxpWod2xrPd6YbXnaKWCTkk2WduzQKdKPUANZFQpft'

/**
 * The guard is the privacy boundary: whatever a caller passes, only the props
 * the allowlist names, holding only the values it enumerates, reach the vendor.
 */
describe('cleanProps', () => {
  it('drops an event that is not on the list', () => {
    expect(cleanProps('click', { currency: 'sol' })).toBeNull()
    expect(cleanProps('checkout_opened ', { currency: 'sol' })).toBeNull()
  })

  it('keeps the props of an allowed event', () => {
    expect(cleanProps('checkout_opened', {
      surface: 'shop',
      currency_count: 2,
      has_items: true
    })).toEqual({ surface: 'shop', currency_count: 2, has_items: true })
  })

  it('drops a prop the allowlist does not name', () => {
    expect(cleanProps('shop_menu_viewed', {
      currency: 'usdc',
      product_count: 4,
      wallet: WALLET,
      invoice: INVOICE,
      memo: 'Coffee for Sara',
      amount: 1_500_000
    })).toEqual({ currency: 'usdc', product_count: 4 })
  })

  it('drops a wallet or an email that sits in an enumerated slot', () => {
    // A stray `capture('checkout_prepared', { currency: address })` is exactly
    // the leak this guard exists for: the slot takes a currency, not a string.
    expect(cleanProps('checkout_prepared', { currency: WALLET, method: 'wallet_relayer' }))
      .toEqual({ method: 'wallet_relayer' })
    expect(cleanProps('checkout_self_paid', { currency: 'sara@example.com' })).toEqual({})
    expect(cleanProps('checkout_wallet_connected', { surface: WALLET, wallet_family: 'none' }))
      .toEqual({ wallet_family: 'none' })
  })

  it('drops a count that is not a count', () => {
    expect(cleanProps('shop_menu_viewed', { currency: 'sol', product_count: INVOICE }))
      .toEqual({ currency: 'sol' })
    expect(cleanProps('shop_menu_viewed', { currency: 'sol', product_count: -1 }))
      .toEqual({ currency: 'sol' })
    expect(cleanProps('shop_menu_viewed', { currency: 'sol', product_count: Number.NaN }))
      .toEqual({ currency: 'sol' })
  })

  it('rounds a fractional count rather than sending a measurement', () => {
    expect(cleanProps('checkout_settled', {
      currency: 'sol',
      method: 'wallet_relayer',
      seconds_to_settle: 9.7
    })).toEqual({ currency: 'sol', method: 'wallet_relayer', seconds_to_settle: 10 })
  })

  it('drops a flag that is not a boolean', () => {
    expect(cleanProps('checkout_opened', {
      surface: 'shop',
      currency_count: 1,
      has_items: 'yes'
    })).toEqual({ surface: 'shop', currency_count: 1 })
  })

  it('carries a closed reason and stage for a drop-out', () => {
    expect(cleanProps('checkout_failed', {
      stage: 'send',
      reason: 'wallet_rejected',
      message: 'User rejected the request.'
    })).toEqual({ stage: 'send', reason: 'wallet_rejected' })
  })
})
