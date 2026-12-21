import { address } from '@vue-solana/nuxt/kit'
import { describe, expect, it } from 'vitest'
import { TOKEN_PROGRAM_ID } from './usePaymentProgram'
import { transferCheckedInstruction } from './useRefund'

/**
 * The one SPL transfer this app builds by hand: TransferChecked (tag 12) with
 * the amount and the mint's decimals, so a token refund moves the invoice's own
 * coin between the two wallets' associated token accounts.
 */
describe('transferCheckedInstruction', () => {
  const source = address('FzXSgvDiVQqQMTwKZ5VwGxVgcAvU5QqZ3q8Z1MRyS7iB')
  const mint = address('4zMMC9srt5Ri5X14GAgXhaHii3GnPAEERYPJgZJDncDU')
  const destination = address('So11111111111111111111111111111111111111112')
  const owner = address('11111111111111111111111111111111')

  it('encodes tag, little-endian amount and decimals', () => {
    const instruction = transferCheckedInstruction(source, mint, destination, owner, 5_000_000, 6)
    // 5,000,000 = 0x4c4b40, little-endian.
    expect([...instruction.data!]).toEqual([12, 64, 75, 76, 0, 0, 0, 0, 0, 6])
    expect(instruction.programAddress).toBe(TOKEN_PROGRAM_ID)
  })

  it('names source, mint, destination and owner in the program order', () => {
    const instruction = transferCheckedInstruction(source, mint, destination, owner, 1, 6)
    expect(instruction.accounts).toEqual([
      { address: source, role: 1 },
      { address: mint, role: 0 },
      { address: destination, role: 1 },
      { address: owner, role: 2 }
    ])
  })
})
