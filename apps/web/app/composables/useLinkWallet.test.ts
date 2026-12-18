import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { shallowRef } from 'vue'
import nacl from 'tweetnacl'
import { decodeBase58, encodeBase58 } from '~/utils/base58'
import { saveWalletSession } from '~/utils/walletLink'
import { VUE_SOLANA_SESSION_PREFIX } from '~/utils/walletLinkMirror'
import { linkWalletFor, signInMessageText, useLinkWallet, relayedWalletSigningOn } from './useLinkWallet'

const confirmTransactionSignature = vi.hoisted(() => vi.fn(async () => ({})))
vi.mock('@vue-solana/nuxt/core', async importOriginal => ({
  ...(await importOriginal<object>()),
  confirmTransactionSignature
}))

/**
 * Plan 0022, Phases 4–6: the wallet actions over the link client, with the
 * link client played by this test.
 */

function memoryStorage() {
  const map = new Map<string, string>()
  return {
    getItem: (key: string) => map.get(key) ?? null,
    setItem: (key: string, value: string) => void map.set(key, value),
    removeItem: (key: string) => void map.delete(key)
  }
}

const ADDRESS = '7Ytt1gCkR5NuMVV6sHYrC3Wt8UwdgVspZGJXjLcU4Vqy'
const PHANTOM = { name: 'Phantom', source: 'deep-link' }
const INPUT = {
  domain: 'payvand.app',
  statement: 'Sign in to Payvand.',
  uri: 'https://payvand.app',
  version: '1',
  nonce: 'nonce-1'
}

let request: ReturnType<typeof vi.fn>
let selectWallet: ReturnType<typeof vi.fn>

function flag(value: string) {
  vi.stubGlobal('useRuntimeConfig', () => ({ public: { relayedWalletSigning: value } }))
}

/** What a connect leaves behind: the session, with the connect's key pair. */
function connected() {
  const dapp = nacl.box.keyPair()
  const wallet = nacl.box.keyPair()
  saveWalletSession({
    walletId: 'phantom',
    address: ADDRESS,
    walletSession: 'wallet-session-1',
    walletEncryptionKey: encodeBase58(wallet.publicKey),
    dappSecretKey: encodeBase58(dapp.secretKey)
  })
}

beforeEach(() => {
  for (const name of ['localStorage', 'sessionStorage']) {
    Object.defineProperty(globalThis, name, { value: memoryStorage(), configurable: true, writable: true })
  }
  flag('on')
  request = vi.fn()
  selectWallet = vi.fn()
  vi.stubGlobal('useWalletLink', () => ({ request, waiting: shallowRef(false), cancel: vi.fn() }))
  vi.stubGlobal('useSolanaWallets', () => ({ selectWallet }))
  vi.stubGlobal('useSolanaWallet', () => ({ wallet: shallowRef(null) }))
  confirmTransactionSignature.mockClear()
})

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('the flag', () => {
  it('is off without the runtime config, and on only when set', () => {
    vi.stubGlobal('useRuntimeConfig', () => {
      throw new Error('no Nuxt here')
    })
    expect(relayedWalletSigningOn()).toBe(false)
    flag('')
    expect(relayedWalletSigningOn()).toBe(false)
    flag('on')
    expect(relayedWalletSigningOn()).toBe(true)
  })

  it('takes only deep-link wallets it knows, and only while on', () => {
    expect(linkWalletFor(PHANTOM)?.id).toBe('phantom')
    expect(linkWalletFor({ name: 'Phantom', source: 'wallet-standard' })).toBeNull()
    expect(linkWalletFor({ name: 'Unknown', source: 'deep-link' })).toBeNull()
    flag('')
    expect(linkWalletFor(PHANTOM)).toBeNull()
  })
})

describe('signInMessageText', () => {
  it('writes the text the API checks', () => {
    expect(signInMessageText(INPUT, ADDRESS)).toBe(
      `payvand.app wants you to sign in with your Solana account:\n${ADDRESS}\n\n`
      + 'Sign in to Payvand.\n\nURI: https://payvand.app\nVersion: 1\nNonce: nonce-1'
    )
  })
})

describe('connect', () => {
  it('hands the session to vue-solana and selects the wallet', async () => {
    request.mockImplementation(async () => {
      connected()
      return { kind: 'connect', address: ADDRESS, session: 'wallet-session-1', walletEncryptionKey: 'k' }
    })

    await expect(useLinkWallet().connect(PHANTOM)).resolves.toBe(ADDRESS)

    expect(request).toHaveBeenCalledWith(expect.objectContaining({ id: 'phantom' }), 'connect', undefined)
    const mirrored = JSON.parse(sessionStorage.getItem(`${VUE_SOLANA_SESSION_PREFIX}phantom`)!)
    expect(mirrored).toMatchObject({ walletId: 'phantom', publicKey: ADDRESS, session: 'wallet-session-1' })
    expect(selectWallet).toHaveBeenCalledWith(PHANTOM)
  })

  it('reads a refusal as the person cancelling', async () => {
    request.mockRejectedValue(new Error('The wallet refused: 4001'))

    await expect(useLinkWallet().connect(PHANTOM)).rejects.toMatchObject({ code: 'USER_REJECTED' })
    expect(selectWallet).not.toHaveBeenCalled()
  })
})

describe('signIn', () => {
  it('signs the sign-in text as a message', async () => {
    connected()
    request.mockResolvedValue({ kind: 'signedMessage', signature: 'sig-1' })

    await expect(useLinkWallet().signIn(PHANTOM, INPUT)).resolves.toEqual({ address: ADDRESS, signature: 'sig-1' })

    const [, method, input] = request.mock.calls[0]!
    expect(method).toBe('signMessage')
    expect(new TextDecoder().decode(decodeBase58(input.message))).toBe(signInMessageText(INPUT, ADDRESS))
  })

  it('connects first when the wallet has no session here', async () => {
    request
      .mockImplementationOnce(async () => {
        connected()
        return { kind: 'connect', address: ADDRESS, session: 's', walletEncryptionKey: 'k' }
      })
      .mockResolvedValueOnce({ kind: 'signedMessage', signature: 'sig-1' })

    await useLinkWallet().signIn(PHANTOM, INPUT)

    expect(request.mock.calls.map(call => call[1])).toEqual(['connect', 'signMessage'])
  })
})

describe('transactions', () => {
  it('signs one transaction per wallet visit, base58 both ways', async () => {
    connected()
    const wire = new Uint8Array([1, 2, 3])
    const signedWire = new Uint8Array([4, 5, 6])
    request.mockResolvedValue({ kind: 'signed', transaction: encodeBase58(signedWire) })

    const signed = await useLinkWallet().signTransactions(PHANTOM, [wire])

    expect(signed).toEqual([signedWire])
    expect(request).toHaveBeenCalledWith(expect.anything(), 'signTransaction', { transaction: encodeBase58(wire) })
  })

  it('refuses to sign for a wallet that never connected here', async () => {
    await expect(useLinkWallet().signTransactions(PHANTOM, [new Uint8Array([1])]))
      .rejects.toMatchObject({ code: 'WALLET_NOT_CONNECTED' })
    expect(request).not.toHaveBeenCalled()
  })

  it('returns the sent signature, and waits for it only when asked', async () => {
    connected()
    request.mockResolvedValue({ kind: 'sent', signature: 'sig-2' })
    const link = useLinkWallet()

    await expect(link.signAndSend(PHANTOM, new Uint8Array([1]), null)).resolves.toBe('sig-2')
    expect(confirmTransactionSignature).not.toHaveBeenCalled()

    const client = {} as never
    await link.signAndSend(PHANTOM, new Uint8Array([1]), { client, options: { commitment: 'confirmed' } })
    expect(confirmTransactionSignature).toHaveBeenCalledWith(client, 'sig-2', { commitment: 'confirmed' })
  })
})
