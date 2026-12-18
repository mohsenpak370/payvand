import { beforeEach, describe, expect, it } from 'vitest'
import nacl from 'tweetnacl'
import { decodeBase58, encodeBase58 } from './base58'
import { saveWalletSession } from './walletLink'
import {
  VUE_SOLANA_SELECTED_KEY,
  VUE_SOLANA_SESSION_PREFIX,
  mirroredSession,
  restoreMirroredSession
} from './walletLinkMirror'

function memoryStorage() {
  const map = new Map<string, string>()
  return {
    getItem: (key: string) => map.get(key) ?? null,
    setItem: (key: string, value: string) => void map.set(key, value),
    removeItem: (key: string) => void map.delete(key)
  }
}

const ADDRESS = '7Ytt1gCkR5NuMVV6sHYrC3Wt8UwdgVspZGJXjLcU4Vqy'
const dapp = nacl.box.keyPair()
const wallet = nacl.box.keyPair()
const SESSION = {
  walletId: 'phantom',
  address: ADDRESS,
  walletSession: 'wallet-session-1',
  walletEncryptionKey: encodeBase58(wallet.publicKey),
  dappSecretKey: encodeBase58(dapp.secretKey)
}

beforeEach(() => {
  for (const name of ['localStorage', 'sessionStorage']) {
    Object.defineProperty(globalThis, name, { value: memoryStorage(), configurable: true, writable: true })
  }
})

describe('mirroredSession', () => {
  it('writes the record vue-solana’s own connect would', () => {
    const record = mirroredSession(SESSION)!
    expect(record).toMatchObject({
      walletId: 'phantom',
      publicKey: ADDRESS,
      session: 'wallet-session-1',
      dappEncryptionPublicKey: encodeBase58(dapp.publicKey),
      walletEncryptionPublicKey: SESSION.walletEncryptionKey
    })
    // The wallet derives the same secret from its side.
    expect(decodeBase58(record.sharedSecret)).toEqual(nacl.box.before(dapp.publicKey, wallet.secretKey))
  })

  it('needs the connect’s key pair', () => {
    expect(mirroredSession({ ...SESSION, dappSecretKey: undefined })).toBeNull()
  })
})

describe('restoreMirroredSession', () => {
  const remember = (value: object) => localStorage.setItem(VUE_SOLANA_SELECTED_KEY, JSON.stringify(value))

  it('puts back the session of a deep-link wallet left connected', () => {
    saveWalletSession(SESSION)
    remember({ name: 'Phantom', platform: 'mobile', source: 'deep-link', connected: true })

    expect(restoreMirroredSession()).toBe('phantom')
    expect(sessionStorage.getItem(`${VUE_SOLANA_SESSION_PREFIX}phantom`)).toContain(ADDRESS)
  })

  it('leaves a disconnected wallet, an extension, and a wallet with no session alone', () => {
    saveWalletSession(SESSION)
    remember({ name: 'Phantom', source: 'deep-link' })
    expect(restoreMirroredSession()).toBeNull()
    remember({ name: 'Phantom', source: 'wallet-standard', connected: true })
    expect(restoreMirroredSession()).toBeNull()
    remember({ name: 'Solflare', source: 'deep-link', connected: true })
    expect(restoreMirroredSession()).toBeNull()
    expect(sessionStorage.getItem(`${VUE_SOLANA_SESSION_PREFIX}phantom`)).toBeNull()
  })
})
