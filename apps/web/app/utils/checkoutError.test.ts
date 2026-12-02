import { describe, expect, it } from 'vitest'
import { CheckoutFailure, checkoutFailure, walletRejected } from './checkoutError'

/** The shape Phantom and the wallet standard throw when the prompt is closed. */
const phantomRejection = Object.assign(new Error('User rejected the request.'), { code: 4001 })

describe('walletRejected', () => {
  it('recognises the wallet standard code', () => {
    expect(walletRejected({ code: 4001, message: '' })).toBe(true)
  })

  it('recognises the wallets\' own wording', () => {
    expect(walletRejected(new Error('User rejected the request.'))).toBe(true)
    expect(walletRejected(new Error('Transaction cancelled'))).toBe(true)
    expect(walletRejected({ name: 'WalletSignTransactionError', message: 'User declined' })).toBe(
      true
    )
  })

  it('leaves anything else alone', () => {
    expect(walletRejected(new Error('custom program error: 0x1'))).toBe(false)
    expect(walletRejected(null)).toBe(false)
  })
})

describe('checkoutFailure', () => {
  it('keeps the code a refusal was thrown with', () => {
    const failure = new CheckoutFailure('treasury_missing', 'no account')
    expect(checkoutFailure(failure, 'fallback')).toEqual({
      code: 'treasury_missing',
      message: 'no account'
    })
  })

  it('reports a closed wallet prompt as a rejection, not a failed payment', () => {
    expect(checkoutFailure(phantomRejection, 'fallback')).toEqual({
      code: 'wallet_rejected',
      message: 'User rejected the request.'
    })
  })

  it('reads the API reason out of what `$fetch` throws', () => {
    const refused = { data: { error: 'The sponsored payment was not accepted: 0x1' } }
    expect(checkoutFailure(refused, 'fallback')).toEqual({
      code: 'chain_rejected',
      message: 'The sponsored payment was not accepted: 0x1'
    })
  })

  it('falls back to the page copy for a throw with no message', () => {
    expect(checkoutFailure({}, 'errors.notSent')).toEqual({
      code: 'unknown',
      message: 'errors.notSent'
    })
  })
})
