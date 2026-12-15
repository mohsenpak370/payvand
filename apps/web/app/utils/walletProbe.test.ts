import { beforeEach, describe, expect, it } from 'vitest'
import nacl from 'tweetnacl'
import {
  PROBE_STORAGE_KEY,
  PROBE_WALLETS,
  pendingProbe,
  readProbeAnswer,
  startProbe
} from './walletProbe'

/**
 * Plan 0022, Phase 1: the probe's own round trip, with the wallet played by this
 * test. It proves the URL carries what a wallet needs, and that the answer the
 * wallet returns is opened with the key the app kept.
 */

const ALPHABET = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'

function encode(bytes: Uint8Array): string {
  let zeros = 0
  while (zeros < bytes.length && bytes[zeros] === 0) zeros++
  let value = 0n
  for (const byte of bytes) value = value * 256n + BigInt(byte)
  let text = ''
  while (value > 0n) {
    text = ALPHABET[Number(value % 58n)] + text
    value /= 58n
  }
  return '1'.repeat(zeros) + text
}

function decode(text: string): Uint8Array {
  let value = 0n
  for (const char of text) value = value * 58n + BigInt(ALPHABET.indexOf(char))
  const bytes: number[] = []
  while (value > 0n) {
    bytes.unshift(Number(value % 256n))
    value /= 256n
  }
  let zeros = 0
  while (zeros < text.length && text[zeros] === '1') zeros++
  return new Uint8Array([...new Array<number>(zeros).fill(0), ...bytes])
}

function memoryStorage() {
  const map = new Map<string, string>()
  return {
    getItem: (key: string) => map.get(key) ?? null,
    setItem: (key: string, value: string) => void map.set(key, value),
    removeItem: (key: string) => void map.delete(key)
  }
}

beforeEach(() => {
  Object.defineProperty(globalThis, 'localStorage', {
    value: memoryStorage(),
    configurable: true,
    writable: true
  })
})

/** What a wallet does with a connect URL: encrypts its answer to the dapp. */
function walletAnswer(dappPublicKey: Uint8Array, payload: object, keyParam: string) {
  const wallet = nacl.box.keyPair()
  const shared = nacl.box.before(dappPublicKey, wallet.secretKey)
  const nonce = nacl.randomBytes(nacl.box.nonceLength)
  const data = nacl.box.after(
    new TextEncoder().encode(JSON.stringify(payload)),
    nonce,
    shared
  )
  const params = new URLSearchParams({
    data: encode(data),
    nonce: encode(nonce),
    [keyParam]: encode(wallet.publicKey)
  })
  return `?${params.toString()}`
}

describe('startProbe', () => {
  it('builds the wallet URL and keeps the secret half in this app', () => {
    const phantom = PROBE_WALLETS[0]!
    const url = new URL(startProbe(phantom, 'https://payvand.app', 'https://payvand.app/wallet/return', 'devnet'))

    expect(url.origin + url.pathname).toBe('https://phantom.app/ul/v1/connect')
    expect(url.searchParams.get('app_url')).toBe('https://payvand.app')
    expect(url.searchParams.get('redirect_link')).toBe('https://payvand.app/wallet/return')
    expect(url.searchParams.get('cluster')).toBe('devnet')
    expect(decode(url.searchParams.get('dapp_encryption_public_key')!)).toHaveLength(32)

    // The secret is in the app, not in the URL that leaves it.
    expect(url.toString()).not.toContain(pendingProbe()!.secretKey)
    expect(localStorage.getItem(PROBE_STORAGE_KEY)).toContain(phantom.id)
  })

  it('names each wallet’s own encryption key parameter', () => {
    for (const wallet of PROBE_WALLETS) {
      startProbe(wallet, 'https://payvand.app', 'https://payvand.app/wallet/return', 'devnet')
      expect(pendingProbe()!.walletId).toBe(wallet.id)
    }
    expect(PROBE_WALLETS.map(wallet => wallet.keyParam)).toEqual([
      'phantom_encryption_public_key',
      'solflare_encryption_public_key',
      'wallet_encryption_public_key'
    ])
  })
})

describe('readProbeAnswer', () => {
  it('opens the answer the wallet encrypted to this app', () => {
    const phantom = PROBE_WALLETS[0]!
    const url = new URL(startProbe(phantom, 'https://payvand.app', 'https://payvand.app/wallet/return', 'devnet'))
    const dappPublicKey = decode(url.searchParams.get('dapp_encryption_public_key')!)

    const answer = walletAnswer(
      dappPublicKey,
      { public_key: '7Ytt1gCkR5NuMVV6sHYrC3Wt8UwdgVspZGJXjLcU4Vqy', session: 'session-token' },
      phantom.keyParam
    )

    expect(readProbeAnswer(answer, pendingProbe()!)).toEqual({
      address: '7Ytt1gCkR5NuMVV6sHYrC3Wt8UwdgVspZGJXjLcU4Vqy',
      session: 'session-token'
    })
  })

  it('reports a refusal instead of a broken answer', () => {
    const phantom = PROBE_WALLETS[0]!
    startProbe(phantom, 'https://payvand.app', 'https://payvand.app/wallet/return', 'devnet')

    expect(() => readProbeAnswer('?errorCode=4001&errorMessage=User%20rejected', pendingProbe()!))
      .toThrow(/User rejected/)
  })

  it('refuses an answer that was encrypted to another key', () => {
    const phantom = PROBE_WALLETS[0]!
    startProbe(phantom, 'https://payvand.app', 'https://payvand.app/wallet/return', 'devnet')

    const stranger = nacl.box.keyPair().publicKey
    const answer = walletAnswer(stranger, { public_key: 'someone-else' }, phantom.keyParam)

    expect(() => readProbeAnswer(answer, pendingProbe()!)).toThrow(/could not be opened/)
  })
})

describe('pendingProbe', () => {
  it('forgets a request older than the wallet keeps it', () => {
    const phantom = PROBE_WALLETS[0]!
    startProbe(phantom, 'https://payvand.app', 'https://payvand.app/wallet/return', 'devnet')
    const stored = JSON.parse(localStorage.getItem(PROBE_STORAGE_KEY)!)
    localStorage.setItem(PROBE_STORAGE_KEY, JSON.stringify({ ...stored, at: Date.now() - 11 * 60 * 1000 }))

    expect(pendingProbe()).toBeNull()
  })
})
