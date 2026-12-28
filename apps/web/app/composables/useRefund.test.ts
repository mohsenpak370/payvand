// @vitest-environment happy-dom
import { address } from '@vue-solana/nuxt/kit'
import { mount } from '@vue/test-utils'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { getCurrentInstance, ref } from 'vue'
import type { MyTransaction } from '~/utils/transactionsPage'
import { TOKEN_PROGRAM_ID } from './usePaymentProgram'
import { transferCheckedInstruction, useRefund } from './useRefund'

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

/**
 * The library finds its plugin with `inject()`, which only works during setup.
 * These stand-ins fail the way it does, so asking for the client or the wallet
 * from the click itself is an error here too.
 */
describe('refund, from a click', () => {
  const SELLER = 'FzXSgvDiVQqQMTwKZ5VwGxVgcAvU5QqZ3q8Z1MRyS7iB'
  const BUYER = 'So11111111111111111111111111111111111111112'

  afterEach(() => vi.unstubAllGlobals())

  function setup() {
    const inSetup = <T>(value: T) => () => {
      if (!getCurrentInstance()) throw new Error('Vue Solana plugin is not installed')
      return value
    }
    const execute = vi.fn(async () => 'signature')
    const refundTransaction = vi.fn(async () => ({ remaining: 0 }))
    const rpc = {
      getLatestBlockhash: () => ({
        send: async () => ({ value: { blockhash: BUYER, lastValidBlockHeight: 1n } })
      }),
      getAccountInfo: () => ({ send: async () => ({ value: {} }) })
    }
    vi.stubGlobal('ref', ref)
    vi.stubGlobal('useI18n', () => ({ t: (key: string) => key }))
    vi.stubGlobal('useShopApi', () => ({ refundTransaction }))
    vi.stubGlobal('apiErrorMessage', (error: Error) => error.message)
    vi.stubGlobal('useSolanaClient', inSetup({ client: { rpc } }))
    vi.stubGlobal('useSolanaSignAndSendTransaction', inSetup({ execute }))

    let refunds!: ReturnType<typeof useRefund>
    mount({
      setup() {
        refunds = useRefund()
        return () => null
      }
    })
    return { refunds, execute, refundTransaction }
  }

  it.each([
    ['sol', 9],
    ['usdc', 6]
  ] as const)('sends and records a %s refund', async (currency, decimals) => {
    const { refunds, execute, refundTransaction } = setup()
    const item = {
      id: 'invoice-1', shop_id: 'shop-1', counterparty: BUYER, currency, decimals, amount: 1_000, refunded_amount: 400
    } as MyTransaction

    const result = await refunds.refund(item, SELLER, 'devnet')

    expect(refunds.failure.value).toBe('')
    expect(result).toEqual({ remaining: 0 })
    expect(execute).toHaveBeenCalledOnce()
    expect(refundTransaction).toHaveBeenCalledWith('shop-1', {
      invoice: 'invoice-1', amount: 600, signature: 'signature'
    })
  })
})
