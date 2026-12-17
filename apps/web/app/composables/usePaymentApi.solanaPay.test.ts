import { describe, expect, it } from 'vitest'
import { encodePaymentToken, unwrapQrText } from './usePaymentApi'

const invoice = JSON.stringify({ v: 1, id: 'pda', seller: 's', reference: 'r', amount_lamports: 0, memo: '', cluster: 'devnet' })

/**
 * The checkout no longer offers a `solana:` link, but a code a wallet made
 * from the API's Solana Pay route still reads back as the invoice, with or
 * without the currency segment in front of the token.
 */
describe('unwrapQrText on a Solana Pay request', () => {
  it('reads the invoice from the last path segment', () => {
    const token = encodePaymentToken(invoice)
    for (const path of [token, `usdc/${token}`]) {
      expect(unwrapQrText(`solana:https://api.payvand.example/api/solana-pay/${path}`)).toBe(invoice)
    }
  })
})
