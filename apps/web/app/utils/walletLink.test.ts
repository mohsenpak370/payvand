import { beforeEach, describe, expect, it } from 'vitest'
import nacl from 'tweetnacl'
import { decodeBase58, encodeBase58 } from './base58'
import {
  LINK_STORAGE_KEY,
  LINK_WALLETS,
  buildLinkUrl,
  clearPendingLink,
  linkWalletById,
  newLinkKeyPair,
  pendingLink,
  readLinkAnswer,
  savePendingLink,
  saveWalletSession,
  walletSession,
  type PendingLink
} from './walletLink'

/**
 * Plan 0022, Phase 3: the wallet played by this test on the other side of the
 * link. It proves each request carries what the wallet needs, and that each
 * answer opens with the key the app kept.
 */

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

const APP = 'https://payvand.app'
const RETURN = 'https://payvand.app/wallet/return'
const CLUSTER = 'devnet'

const phantom = linkWalletById('phantom')!

function pending(method: PendingLink['method'], secretKey: string): PendingLink {
  const request: PendingLink = {
    sessionId: 'session-1',
    pollToken: 'poll-1',
    walletId: 'phantom',
    method,
    secretKey,
    walletSession: method === 'connect' ? undefined : 'wallet-session-1'
  }
  savePendingLink(request)
  return request
}

/** What a wallet does: opens the payload sealed to it, and seals its answer. */
function walletSide(
  dappPublicKey: Uint8Array,
  answer: object,
  keyParam: string,
  sealWith?: nacl.BoxKeyPair
) {
  const wallet = sealWith ?? nacl.box.keyPair()
  const shared = nacl.box.before(dappPublicKey, wallet.secretKey)
  const nonce = nacl.randomBytes(nacl.box.nonceLength)
  const data = nacl.box.after(new TextEncoder().encode(JSON.stringify(answer)), nonce, shared)
  const params = new URLSearchParams({
    data: encodeBase58(data),
    nonce: encodeBase58(nonce),
    [keyParam]: encodeBase58(wallet.publicKey)
  })
  return { query: `?${params}`, wallet }
}

describe('buildLinkUrl', () => {
  it('asks a wallet to connect, carrying only what a connect needs', () => {
    const pair = newLinkKeyPair()
    pending('connect', pair.secretKey)

    const url = new URL(buildLinkUrl({
      wallet: phantom,
      method: 'connect',
      sessionId: 'session-1',
      answerKey: 'answer-1',
      dappPublicKey: pair.publicKey,
      dappSecretKey: pair.secretKey,
      appUrl: APP,
      redirectUrl: RETURN,
      cluster: CLUSTER
    }))

    expect(`${url.origin}${url.pathname}`).toBe('https://phantom.app/ul/v1/connect')
    expect(url.searchParams.get('app_url')).toBe(APP)
    expect(url.searchParams.get('cluster')).toBe(CLUSTER)
    expect(url.searchParams.get('dapp_encryption_public_key')).toBe(encodeBase58(pair.publicKey))

    const redirect = new URL(url.searchParams.get('redirect_link')!)
    expect(`${redirect.origin}${redirect.pathname}`).toBe(RETURN)
    expect(redirect.searchParams.get('s')).toBe('session-1')
    expect(redirect.searchParams.get('k')).toBe('answer-1')
    // The secret half stays on this device.
    expect(url.toString()).not.toContain(pair.secretKey)
  })

  it('names each wallet’s own encryption key parameter', () => {
    expect(LINK_WALLETS.map(wallet => wallet.keyParam)).toEqual([
      'phantom_encryption_public_key',
      'solflare_encryption_public_key',
      'wallet_encryption_public_key'
    ])
  })

  it('carries the same connect to each of the three wallets', () => {
    const pair = newLinkKeyPair()
    pending('connect', pair.secretKey)

    const paths = LINK_WALLETS.map((wallet) => {
      const url = new URL(buildLinkUrl({
        wallet,
        method: 'connect',
        sessionId: 'session-1',
        answerKey: 'answer-1',
        dappPublicKey: pair.publicKey,
        dappSecretKey: pair.secretKey,
        appUrl: APP,
        redirectUrl: RETURN,
        cluster: CLUSTER
      }))
      return `${url.origin}${url.pathname}`
    })

    expect(paths).toEqual([
      'https://phantom.app/ul/v1/connect',
      'https://solflare.com/ul/v1/connect',
      'https://backpack.app/ul/v1/connect'
    ])
  })

  it('refuses to sign before the wallet has connected', () => {
    const pair = newLinkKeyPair()
    pending('signTransaction', pair.secretKey)

    expect(() => buildLinkUrl({
      wallet: phantom,
      method: 'signTransaction',
      sessionId: 'session-1',
      answerKey: 'answer-1',
      dappPublicKey: pair.publicKey,
      dappSecretKey: pair.secretKey,
      appUrl: APP,
      redirectUrl: RETURN,
      cluster: CLUSTER,
      transaction: 'AQAAAA=='
    })).toThrow(/not connected/)
  })

  it('seals a transaction to a connected wallet, and the wallet can open it', () => {
    const pair = newLinkKeyPair()
    const wallet = nacl.box.keyPair()
    pending('signTransaction', pair.secretKey)
    saveWalletSession({
      walletId: 'phantom',
      address: '7Ytt1gCkR5NuMVV6sHYrC3Wt8UwdgVspZGJXjLcU4Vqy',
      walletSession: 'wallet-session-1',
      walletEncryptionKey: encodeBase58(wallet.publicKey)
    })

    const url = new URL(buildLinkUrl({
      wallet: phantom,
      method: 'signTransaction',
      sessionId: 'session-1',
      answerKey: 'answer-1',
      dappPublicKey: pair.publicKey,
      dappSecretKey: pair.secretKey,
      appUrl: APP,
      redirectUrl: RETURN,
      cluster: CLUSTER,
      transaction: 'AQAAAA=='
    }))

    expect(`${url.origin}${url.pathname}`).toBe('https://phantom.app/ul/v1/signTransaction')
    const shared = nacl.box.before(pair.publicKey, wallet.secretKey)
    const opened = nacl.box.open.after(
      decodeBase58(url.searchParams.get('payload')!),
      decodeBase58(url.searchParams.get('nonce')!),
      shared
    )
    expect(opened).not.toBeNull()
    expect(JSON.parse(new TextDecoder().decode(opened!))).toEqual({
      transaction: 'AQAAAA==',
      session: 'wallet-session-1'
    })
  })
})

describe('readLinkAnswer', () => {
  it('opens a connect and names the address, the session and the wallet key', () => {
    const pair = newLinkKeyPair()
    const request = pending('connect', pair.secretKey)
    const { query, wallet } = walletSide(
      pair.publicKey,
      { public_key: '7Ytt1gCkR5NuMVV6sHYrC3Wt8UwdgVspZGJXjLcU4Vqy', session: 'wallet-session-1' },
      phantom.keyParam
    )

    expect(readLinkAnswer(query, request)).toEqual({
      kind: 'connect',
      address: '7Ytt1gCkR5NuMVV6sHYrC3Wt8UwdgVspZGJXjLcU4Vqy',
      session: 'wallet-session-1',
      walletEncryptionKey: encodeBase58(wallet.publicKey)
    })
  })

  it('opens a signed transaction, with the key the connect stored', () => {
    const pair = newLinkKeyPair()
    const wallet = nacl.box.keyPair()
    saveWalletSession({
      walletId: 'phantom',
      address: '7Ytt1gCkR5NuMVV6sHYrC3Wt8UwdgVspZGJXjLcU4Vqy',
      walletSession: 'wallet-session-1',
      walletEncryptionKey: encodeBase58(wallet.publicKey)
    })
    const request = pending('signTransaction', pair.secretKey)
    const { query } = walletSide(pair.publicKey, { transaction: 'signed-wire' }, phantom.keyParam, wallet)
    // A sign answer carries no key of its own: the stored one is used.
    const withoutKey = query.replace(/&phantom_encryption_public_key=[^&]*/, '')

    expect(readLinkAnswer(withoutKey, request)).toEqual({
      kind: 'signed',
      transaction: 'signed-wire'
    })
  })

  it('reports a refusal instead of a broken answer', () => {
    const pair = newLinkKeyPair()
    const request = pending('connect', pair.secretKey)

    expect(() => readLinkAnswer('?errorCode=4001&errorMessage=User%20rejected', request))
      .toThrow(/User rejected/)
  })

  it('refuses an answer sealed to another app', () => {
    const pair = newLinkKeyPair()
    const request = pending('connect', pair.secretKey)
    const { query } = walletSide(nacl.box.keyPair().publicKey, { public_key: 'x', session: 'y' }, phantom.keyParam)

    expect(() => readLinkAnswer(query, request)).toThrow(/could not be opened/)
  })
})

describe('the pending request', () => {
  it('is kept for ten minutes and no longer', () => {
    const pair = newLinkKeyPair()
    pending('connect', pair.secretKey)
    expect(pendingLink()?.sessionId).toBe('session-1')

    const stored = JSON.parse(localStorage.getItem(LINK_STORAGE_KEY)!)
    localStorage.setItem(LINK_STORAGE_KEY, JSON.stringify({
      ...stored,
      pending: { ...stored.pending, at: Date.now() - 11 * 60 * 1000 }
    }))
    expect(pendingLink()).toBeNull()
  })

  it('goes away with its session once the answer is applied', () => {
    const pair = newLinkKeyPair()
    pending('connect', pair.secretKey)
    clearPendingLink()
    expect(pendingLink()).toBeNull()
    expect(walletSession('phantom')).toBeNull()
  })
})
