import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { address } from '@vue-solana/nuxt/kit'
import { createKidsInvoice, kidsInvoicePath } from '~/utils/kidsInvoice'
import { buildInstruction, createReference } from './usePaymentProgram'
import { useKidsPayment } from './useKidsPayment'

const me = createReference()
const friend = createReference()
const relayer = createReference()

let held: string | null
let status: string
let sponsor: object
let settleFails: boolean
let minPayable: number
const fetchMock = vi.fn()
const signSettle = vi.fn(async (wire: ArrayLike<number>) => wire)
const wallet = { address: me, signSettle }

beforeEach(() => {
  held = '10000000'
  status = 'pending'
  sponsor = { available: true, address: relayer }
  settleFails = false
  minPayable = 27_736
  signSettle.mockClear()
  fetchMock.mockReset().mockImplementation(async (url: string) => {
    if (url.startsWith('/api/payments/')) return { status }
    if (url === '/api/sponsor') return sponsor
    if (url === '/api/sponsor/prepare') return { transaction: 'AAAA', signature: 's' }
    status = 'settled'
    if (settleFails) throw new Error('lost')
    return { signature: 's' }
  })
  vi.stubGlobal('$fetch', fetchMock)
  vi.stubGlobal('appT', (key: string) => key)
  vi.stubGlobal('buildInstruction', buildInstruction)
  vi.stubGlobal('useRuntimeConfig', () => ({ public: { apiBase: '', cluster: 'devnet' } }))
  vi.stubGlobal('useInvoiceCosts', () => ({
    estimateInvoiceCosts: async () => ({ minPayable, treasuryTokenAccountMissing: false })
  }))
  vi.stubGlobal('useSolanaClient', () => ({
    client: {
      rpc: {
        getAccountInfo: () => ({ send: async () => ({ value: held === null ? null : {} }) }),
        getTokenAccountBalance: () => ({ send: async () => ({ value: { amount: held } }) })
      }
    }
  }))
})
afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

const invoiceFor = (amount = 2_000_000) => createKidsInvoice(friend, 'usdc', amount, 'devnet')
const urls = () => fetchMock.mock.calls.map(call => call[0])

describe('paying a kids code', () => {
  it('goes through the relayer, signs its own settle, and sends no session', async () => {
    const invoice = await invoiceFor()
    await useKidsPayment().pay(wallet, invoice)
    const [, paidBy, settle] = signSettle.mock.calls[0] as unknown as [unknown, string, { accounts: { address: string }[] }]
    expect(paidBy).toBe(relayer)
    const accounts = settle.accounts.map(account => account.address)
    for (const key of [me, friend, invoice.id, relayer]) expect(accounts).toContain(key)
    for (const [, options] of fetchMock.mock.calls) expect(options?.headers).toBeUndefined()
    expect(fetchMock).toHaveBeenCalledWith('/api/sponsor/settle', expect.objectContaining({
      body: expect.objectContaining({ buyer: me, seller: friend, amount: 2_000_000, transaction: 'AAAA' })
    }))
  })

  it.each([
    ['notEnough', () => {
      held = '1999999'
    }],
    ['notEnough', () => {
      held = null
    }],
    ['alreadyPaid', () => {
      status = 'settled'
    }],
    ['later', () => {
      sponsor = { available: false, address: relayer }
    }],
    ['later', () => {
      sponsor = { available: false, address: relayer, paused: 'anonymous' }
    }]
  ])('stops with %s before anything is prepared or signed', async (code, set) => {
    set()
    await expect(useKidsPayment().pay(wallet, await invoiceFor())).rejects.toMatchObject({ code })
    expect(urls()).not.toContain('/api/sponsor/prepare')
    expect(signSettle).not.toHaveBeenCalled()
  })

  it('sends nothing when the wallet refuses the prepared transaction', async () => {
    signSettle.mockRejectedValueOnce(new Error('not this payment'))
    await expect(useKidsPayment().pay(wallet, await invoiceFor())).rejects.toThrow()
    expect(urls()).not.toContain('/api/sponsor/settle')
  })

  it('counts a payment as paid when only the answer was lost', async () => {
    settleFails = true
    await expect(useKidsPayment().pay(wallet, await invoiceFor())).resolves.toBeUndefined()
  })
})

describe('asking for money', () => {
  it('needs a wallet that has held the coin, and an amount above the fee floor', async () => {
    const { ask } = useKidsPayment()
    expect(await ask(me, 'usdc', 1_000_000)).toMatchObject({ seller: me, amount: 1_000_000 })
    minPayable = 1_000_001
    await expect(ask(me, 'usdc', 1_000_000)).rejects.toMatchObject({ code: 'tooSmall' })
    held = null
    await expect(ask(me, 'usdc', 1_000_000)).rejects.toMatchObject({ code: 'needMoneyFirst' })
  })

  it('refuses the other coin and codes that are not ours', async () => {
    const { read } = useKidsPayment()
    const path = kidsInvoicePath(await invoiceFor())
    expect((await read(path, 'usdc')).seller).toBe(address(friend))
    await expect(read(path, 'eurc')).rejects.toMatchObject({ code: 'otherCoin' })
    await expect(read('hello', 'usdc')).rejects.toMatchObject({ code: 'notOurCode' })
  })

  it('keeps looking through a failed read, and stops when the screen closes', async () => {
    vi.useFakeTimers()
    const { waitUntilPaid } = useKidsPayment()
    const invoice = await invoiceFor()
    fetchMock.mockRejectedValueOnce(new Error('offline'))
    const seen = waitUntilPaid(invoice)
    await vi.advanceTimersByTimeAsync(3_000)
    status = 'settled'
    await vi.advanceTimersByTimeAsync(3_000)
    expect(await seen).toBe(true)

    status = 'pending'
    const closing = new AbortController()
    const waiting = waitUntilPaid(invoice, { signal: closing.signal })
    await vi.advanceTimersByTimeAsync(0)
    closing.abort()
    await vi.advanceTimersByTimeAsync(3_000)
    expect(await waiting).toBe(false)
  })
})
