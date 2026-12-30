import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, effectScope, nextTick, onScopeDispose, ref, watch } from 'vue'
import type { EffectScope } from 'vue'
import { estimateCartTotal } from './useShop'
import type { AppliedDiscount, CartLine } from './useShop'
import { useShopCartQuote } from './useShopCartQuote'

const TEN_OFF: AppliedDiscount = { code: 'TEN', percent_off: 0, amount_off: 10_000_000 }

/** Prices one 5 USDC item the way the API does, with its refusal of `TEN`. */
const shopQuote = vi.fn(async (_shop: string, items: { quantity: number }[], code?: string) => {
  const subtotal = items[0]!.quantity * 5_000_000
  if (code && subtotal <= TEN_OFF.amount_off!) {
    throw Object.assign(new Error('400'), {
      statusCode: 400,
      data: { error: 'Too much.', code: 'discount_exceeds_price', currency: 'usdc', amount: 10_000_000 }
    })
  }
  return {
    currency: 'usdc',
    accepted_currencies: ['usdc'],
    discount: code ? TEN_OFF : null,
    options: [{ currency: 'usdc', subtotal, total: code ? subtotal - 10_000_000 : subtotal }]
  }
})

describe('useShopCartQuote', () => {
  let scope: EffectScope
  const lines = ref<CartLine[]>([])

  function setQuantity(quantity: number) {
    lines.value = quantity ? [{ variant: { id: 'tea' }, quantity } as CartLine] : []
  }

  async function settle() {
    await nextTick()
    await vi.advanceTimersByTimeAsync(300)
  }

  function open() {
    return scope.run(() => useShopCartQuote(ref('shop-1'), lines, () => undefined))!
  }

  beforeEach(() => {
    vi.useFakeTimers()
    shopQuote.mockClear()
    vi.stubGlobal('ref', ref)
    vi.stubGlobal('computed', computed)
    vi.stubGlobal('watch', watch)
    vi.stubGlobal('onScopeDispose', onScopeDispose)
    vi.stubGlobal('useI18n', () => ({ t: (key: string) => key }))
    vi.stubGlobal('useShopApi', () => ({ shopQuote }))
    scope = effectScope()
    setQuantity(3)
  })

  afterEach(() => {
    scope.stop()
    vi.useRealTimers()
    vi.unstubAllGlobals()
  })

  it('charges the full price while the code does not fit, and uses it again when it does', async () => {
    const cart = open()
    await cart.applyDiscount('TEN')
    expect(cart.quote.value?.options[0]?.total).toBe(5_000_000)
    expect(cart.payableCode.value).toBe('TEN')

    setQuantity(1)
    await settle()
    expect(cart.quote.value?.options[0]?.total).toBe(5_000_000)
    expect(cart.quote.value?.discount).toBeNull()
    expect(cart.discountError.value).toBe('shopMenu.discountExceedsPrice')
    expect(cart.quoteError.value).toBe('')
    expect(cart.appliedDiscount.value?.code).toBe('TEN')
    expect(cart.payableCode.value).toBeUndefined()

    setQuantity(4)
    await settle()
    expect(cart.quote.value?.options[0]?.total).toBe(10_000_000)
    expect(cart.discountError.value).toBe('')
    expect(cart.payableCode.value).toBe('TEN')
  })

  it('says why a new code was refused and still prices the cart', async () => {
    setQuantity(1)
    const cart = open()
    await cart.applyDiscount('TEN')
    expect(cart.discountError.value).toBe('shopMenu.discountExceedsPrice')
    expect(cart.appliedDiscount.value).toBeNull()
    expect(cart.quote.value?.options[0]?.total).toBe(5_000_000)
  })

  it('does not drop the code when the API gives no answer', async () => {
    const cart = open()
    await cart.applyDiscount('TEN')
    shopQuote.mockRejectedValueOnce(new Error('offline'))
    setQuantity(4)
    await settle()
    expect(cart.quote.value).toBeNull()
    expect(cart.quoteError.value).not.toBe('')
    expect(cart.payableCode.value).toBe('TEN')
  })

  it('shows the cart its own refusal, not the code’s', async () => {
    const cart = open()
    await cart.applyDiscount('TEN')
    const soldOut = Object.assign(new Error('400'), { statusCode: 400, data: { error: 'Sold out.' } })
    shopQuote.mockRejectedValueOnce(soldOut).mockRejectedValueOnce(soldOut)
    setQuantity(4)
    await settle()
    expect(cart.quoteError.value).toBe('Sold out.')
    expect(cart.discountError.value).toBe('')
  })
})

describe('estimateCartTotal', () => {
  it('takes a code off only when something is left to pay', () => {
    expect(estimateCartTotal(15_000_000, TEN_OFF)).toBe(5_000_000)
    expect(estimateCartTotal(10_000_000, TEN_OFF)).toBe(10_000_000)
    expect(estimateCartTotal(5_000_000, TEN_OFF)).toBe(5_000_000)
    expect(estimateCartTotal(5_000_000, null)).toBe(5_000_000)
    expect(estimateCartTotal(100, { code: 'P', percent_off: 50, max_discount: 20 })).toBe(80)
  })
})
