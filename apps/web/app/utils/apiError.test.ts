import { priceInCurrency } from '~/composables/useShop'
import { describe, expect, it } from 'vitest'
import { apiErrorMessage, isInvalidDiscountError, isRpcTransportError, priceErrorMessage } from './apiError'

/** What ofetch throws for a non-2xx answer: a request line, and the body in `data`. */
function fetchError(status: number, data?: unknown) {
  return Object.assign(new Error(`[POST] "https://api.example/api/sponsor/budget/settle": ${status}`), {
    name: 'FetchError',
    data
  })
}

describe('apiErrorMessage', () => {
  it('reads the API sentence from the body', () => {
    const error = fetchError(400, { error: 'The sponsored allowance was not accepted. Try again in a moment.' })
    expect(apiErrorMessage(error, 'fallback')).toBe(
      'The sponsored allowance was not accepted. Try again in a moment.'
    )
  })

  it('never shows the request line ofetch puts in its message', () => {
    expect(apiErrorMessage(fetchError(400), 'fallback')).toBe('fallback')
  })

  it('keeps a plain error message', () => {
    expect(apiErrorMessage(new Error('The wallet refused.'), 'fallback')).toBe('The wallet refused.')
  })
})

describe('priceErrorMessage', () => {
  const t = (key: string, params: Record<string, string>) => `${key}:${params.min}`

  it('turns a fee-floor refusal into the translated minimum-price message', () => {
    const error = fetchError(400, {
      error: 'Any wording at all.',
      code: 'price_too_small',
      currency: 'usdc',
      minimum: 63_485
    })

    expect(priceErrorMessage(error, t, 'fallback')).toBe('sell.priceTooSmall:0.063485 USDC')
  })

  it('says a discount is too large rather than the price too small', () => {
    const error = fetchError(400, {
      error: 'Any wording at all.',
      code: 'discount_too_large',
      currency: 'sol',
      minimum: 813_401
    })

    expect(priceErrorMessage(error, t, 'fallback')).toBe('sell.discountTooLarge:0.000813401 SOL')
  })

  it('names the amount of a discount that is more than the price', () => {
    expect(priceErrorMessage(fetchError(400, {
      error: 'English.', code: 'discount_exceeds_price', currency: 'usdc', amount: 10_000_000
    }), (key, params) => `${key} ${JSON.stringify(params)}`, 'fallback'))
      .toBe(`shopMenu.discountExceedsPrice {"amount":"${priceInCurrency(10_000_000, 'usdc')}"}`)
  })

  it('reads any other failure as apiErrorMessage does', () => {
    expect(priceErrorMessage(fetchError(400, { error: 'That price is too large.' }), t, 'fallback'))
      .toBe('That price is too large.')
    expect(priceErrorMessage(fetchError(400, { error: 'Too small.', code: 'price_too_small' }), t, 'fallback'))
      .toBe('Too small.')
    expect(priceErrorMessage(fetchError(500), t, 'fallback')).toBe('fallback')
    expect(priceErrorMessage(null, t, 'fallback')).toBe('fallback')
  })
})

describe('isInvalidDiscountError', () => {
  it('recognises an unknown or badly formed discount code', () => {
    expect(isInvalidDiscountError(fetchError(400, { error: 'That discount code is not valid.' }))).toBe(true)
    expect(isInvalidDiscountError(fetchError(400, {
      error: 'A discount code is 3 to 32 letters, numbers, dashes or underscores.'
    }))).toBe(true)
  })

  it('leaves other failures alone', () => {
    expect(isInvalidDiscountError(fetchError(400, {
      error: 'The exchange rate is unavailable right now. Try again in a moment.'
    }))).toBe(false)
    expect(isInvalidDiscountError(new Error('That discount code is not valid.'))).toBe(false)
    expect(isInvalidDiscountError(null)).toBe(false)
  })
})

describe('isRpcTransportError', () => {
  it('recognises Kit’s HTTP transport error, a 429 most of the time', () => {
    const busy = Object.assign(new Error('Solana error #8100002; Decode this error by running …'), {
      context: { __code: 8100002, statusCode: 429 }
    })
    expect(isRpcTransportError(busy)).toBe(true)
    expect(isRpcTransportError(new Error('Solana error #8100002; Decode …'))).toBe(true)
  })

  it('leaves every other failure alone', () => {
    expect(isRpcTransportError(new Error('The wallet refused.'))).toBe(false)
    expect(isRpcTransportError({ context: { __code: 7050001 } })).toBe(false)
    expect(isRpcTransportError(null)).toBe(false)
  })
})
