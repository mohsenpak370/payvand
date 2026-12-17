// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { encodeBase58 } from '~/utils/base58'

const authorize = vi.fn()
const signTransactions = vi.fn()

vi.mock('@solana-mobile/mobile-wallet-adapter-protocol', () => ({
  // One session: the callback is the whole visit to the wallet.
  transact: async (callback: (wallet: unknown) => Promise<unknown>) =>
    await callback({ authorize, signTransactions })
}))

const { mobileWalletChain, payInOneMobileVisit } = await import('./useMobileWalletCheckout')

const BUYER = Uint8Array.from({ length: 32 }, (_, index) => index + 1)
const SIGNATURE = Uint8Array.from({ length: 64 }, (_, index) => 200 - index)
const b64 = (bytes: Uint8Array) => btoa(String.fromCharCode(...bytes))
const INPUT = {
  domain: 'payvand.app',
  statement: 'Sign in to Payvand',
  uri: 'https://payvand.app',
  version: '1',
  nonce: 'nonce-1'
}

beforeEach(() => {
  vi.stubGlobal('encodeBase58', encodeBase58)
  authorize.mockResolvedValue({
    accounts: [{ address: b64(BUYER) }],
    auth_token: 'token',
    sign_in_result: { address: b64(BUYER), signed_message: b64(new Uint8Array(4)), signature: b64(SIGNATURE) }
  })
  signTransactions.mockImplementation(async ({ payloads }: { payloads: string[] }) => ({
    signed_payloads: payloads.map(payload => `${payload}`)
  }))
})

afterEach(() => {
  vi.clearAllMocks()
  vi.unstubAllGlobals()
})

describe('payInOneMobileVisit', () => {
  it('connects with the sign-in fields, signs in, then pays with the same wallet', async () => {
    const order: string[] = []
    const signIn = vi.fn(async () => {
      order.push('signin')
    })
    const pay = vi.fn(async (wallet: { address: string, signTransactions: (wires: Uint8Array[]) => Promise<ArrayLike<number>[]> }) => {
      order.push('pay')
      expect(wallet.address).toBe(encodeBase58(BUYER))
      const [signed] = await wallet.signTransactions([Uint8Array.from([1, 2, 3])])
      expect(Array.from(signed!)).toEqual([1, 2, 3])
    })

    await payInOneMobileVisit({ cluster: 'devnet', signInInput: INPUT, signIn, pay })

    expect(authorize).toHaveBeenCalledWith(expect.objectContaining({
      chain: 'solana:devnet',
      sign_in_payload: INPUT
    }))
    expect(signIn).toHaveBeenCalledWith({
      address: encodeBase58(BUYER),
      signature: encodeBase58(SIGNATURE),
      nonce: 'nonce-1'
    })
    expect(order).toEqual(['signin', 'pay'])
    expect(signTransactions).toHaveBeenCalledTimes(1)
  })

  it('still pays when the wallet is not linked to an account', async () => {
    const pay = vi.fn(async () => {})
    await payInOneMobileVisit({
      cluster: 'devnet',
      signInInput: INPUT,
      signIn: async () => { throw new Error('That wallet is not linked to an account yet.') },
      pay
    })
    expect(pay).toHaveBeenCalledTimes(1)
  })

  it('connects without a sign-in when there are no fields, and signs nobody in', async () => {
    const signIn = vi.fn(async () => {})
    await payInOneMobileVisit({ cluster: 'devnet', signInInput: null, signIn, pay: async () => {} })
    expect(authorize.mock.calls[0]![0]).not.toHaveProperty('sign_in_payload')
    expect(signIn).not.toHaveBeenCalled()
  })

  it('pays nothing when the wallet authorizes no account', async () => {
    authorize.mockResolvedValueOnce({ accounts: [], auth_token: 'token' })
    const pay = vi.fn(async () => {})
    await expect(
      payInOneMobileVisit({ cluster: 'devnet', signInInput: null, signIn: async () => {}, pay })
    ).rejects.toThrow()
    expect(pay).not.toHaveBeenCalled()
  })
})

describe('mobileWalletChain', () => {
  it('names the chain the wallet expects', () => {
    expect(mobileWalletChain('devnet')).toBe('solana:devnet')
    expect(mobileWalletChain('mainnet-beta')).toBe('solana:mainnet')
  })
})
