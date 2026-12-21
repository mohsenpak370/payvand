/**
 * The link client (plan 0022) connects a deep-link wallet itself, but the rest
 * of the app reads the connected wallet from vue-solana. vue-solana's iPhone
 * adapter reads its session from shared storage (`localStorage` by default
 * since 4.17.0), so writing the link session there in its format is all it
 * takes for the library to see the wallet as connected, with the address the
 * link answer gave.
 *
 * The link session and vue-solana's session both live in `localStorage`;
 * `restoreMirroredSession` puts it back on start-up if the library's copy is
 * gone.
 */
import nacl from 'tweetnacl'
import { decodeBase58, encodeBase58 } from './base58'
import { type LinkWalletSession, linkWalletById, walletSession } from './walletLink'

/** vue-solana's key for a deep-link wallet's session, per wallet id. */
export const VUE_SOLANA_SESSION_PREFIX = 'vue-solana:ios-wallet:session:'
/** vue-solana's record of the wallet picked last, and whether it was connected. */
export const VUE_SOLANA_SELECTED_KEY = 'vue-solana:selected-wallet'

/** The record vue-solana's own callback writes after a deep-link connect. */
export interface MirroredSession {
  walletId: string
  publicKey: string
  session: string
  dappEncryptionPublicKey: string
  dappEncryptionSecretKey: string
  walletEncryptionPublicKey: string
  sharedSecret: string
}

export function mirroredSession(session: LinkWalletSession): MirroredSession | null {
  if (!session.dappSecretKey) return null
  const secret = decodeBase58(session.dappSecretKey)
  const pair = nacl.box.keyPair.fromSecretKey(secret)
  return {
    walletId: session.walletId,
    publicKey: session.address,
    session: session.walletSession,
    dappEncryptionPublicKey: encodeBase58(pair.publicKey),
    dappEncryptionSecretKey: session.dappSecretKey,
    walletEncryptionPublicKey: session.walletEncryptionKey,
    sharedSecret: encodeBase58(nacl.box.before(decodeBase58(session.walletEncryptionKey), secret))
  }
}

function sharedStore(): Storage | null {
  try {
    return globalThis.localStorage ?? null
  } catch {
    return null
  }
}

/** Writes the link session where vue-solana looks; false when it cannot. */
export function mirrorLinkSession(session: LinkWalletSession): boolean {
  const record = mirroredSession(session)
  const store = sharedStore()
  if (!record || !store) return false
  store.setItem(`${VUE_SOLANA_SESSION_PREFIX}${session.walletId}`, JSON.stringify(record))
  return true
}

/**
 * On start-up: when vue-solana remembers a deep-link wallet as connected and
 * this app holds its link session, mirror it again. Returns the wallet id it
 * restored, or null. A wallet the person disconnected is stored without
 * `connected`, so it stays disconnected.
 */
export function restoreMirroredSession(): string | null {
  let selected: { name?: unknown, source?: unknown, connected?: unknown } | null
  try {
    selected = JSON.parse(globalThis.localStorage?.getItem(VUE_SOLANA_SELECTED_KEY) ?? 'null')
  } catch {
    return null
  }
  if (!selected || selected.connected !== true || selected.source !== 'deep-link') return null
  if (typeof selected.name !== 'string') return null
  const wallet = linkWalletById(selected.name.toLowerCase())
  const session = wallet && walletSession(wallet.id)
  if (!session) return null
  if (sharedStore()?.getItem(`${VUE_SOLANA_SESSION_PREFIX}${session.walletId}`)) return null
  return mirrorLinkSession(session) ? session.walletId : null
}
