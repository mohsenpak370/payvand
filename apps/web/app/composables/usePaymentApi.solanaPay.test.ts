import { describe, expect, it } from 'vitest'
import { solanaPayUrl, unwrapQrText } from './usePaymentApi'

const invoice = JSON.stringify({ v: 1, id: 'pda', seller: 's', reference: 'r', amount_lamports: 0, memo: '', cluster: 'devnet' })

describe('solanaPayUrl', () => {
  it('keeps the original shape for SOL, so a link works against an older API', () => {
    expect(solanaPayUrl(invoice, 'https://api.payvand.example/')).toMatch(
      /^solana:https:\/\/api\.payvand\.example\/api\/solana-pay\/[\w-]+$/
    )
  })

  it('names a token before the invoice, so the wallet is handed a token settle', () => {
    expect(solanaPayUrl(invoice, 'https://api.payvand.example', 'usdc')).toMatch(
      /^solana:https:\/\/api\.payvand\.example\/api\/solana-pay\/usdc\/[\w-]+$/
    )
  })

  it('still reads back as the invoice, whichever currency it names', () => {
    for (const currency of ['sol', 'usdc', 'eurc'] as const) {
      expect(unwrapQrText(solanaPayUrl(invoice, 'https://api.payvand.example', currency))).toBe(invoice)
    }
  })
})
