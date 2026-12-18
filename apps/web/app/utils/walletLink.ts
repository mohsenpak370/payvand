/**
 * The wallet deep-link protocol, without the browser: the requests the app
 * sends, the answer it opens, and the little that must survive between them.
 *
 * iOS opens a wallet's answer in the default browser, and the installed app has
 * storage of its own, so the two never meet. The app keeps the key pair and the
 * pending request here in `localStorage`, the sealed answer waits in the API
 * (see `wallet/sessions.rs`), and the app polls it. Every platform without an
 * injected wallet takes this road, so iOS, Android and desktop run one path.
 *
 * Provenance: the URLs and payloads are the three wallets' own documented deep
 * links — Phantom `phantom_encryption_public_key`, Solflare
 * `solflare_encryption_public_key`, Backpack `wallet_encryption_public_key`.
 */
import nacl from 'tweetnacl'
import { decodeBase58, encodeBase58 } from './base58'

/** The pending request and the wallet session live here, keyed by one name. */
export const LINK_STORAGE_KEY = 'payvand.wallet.link'
/** A wallet forgets a request after ten minutes; so do we. */
export const LINK_TTL_MS = 10 * 60 * 1000

export type LinkMethod = 'connect' | 'signTransaction' | 'signAndSendTransaction' | 'signMessage'

export interface LinkWallet {
  id: string
  name: string
  connectUrl: string
  signTransactionUrl: string
  signAndSendTransactionUrl: string
  signMessageUrl: string
  /** The query parameter this wallet puts its encryption public key in. */
  keyParam: string
}

export const LINK_WALLETS: LinkWallet[] = [
  {
    id: 'phantom',
    name: 'Phantom',
    connectUrl: 'https://phantom.app/ul/v1/connect',
    signTransactionUrl: 'https://phantom.app/ul/v1/signTransaction',
    signAndSendTransactionUrl: 'https://phantom.app/ul/v1/signAndSendTransaction',
    signMessageUrl: 'https://phantom.app/ul/v1/signMessage',
    keyParam: 'phantom_encryption_public_key'
  },
  {
    id: 'solflare',
    name: 'Solflare',
    connectUrl: 'https://solflare.com/ul/v1/connect',
    signTransactionUrl: 'https://solflare.com/ul/v1/signTransaction',
    signAndSendTransactionUrl: 'https://solflare.com/ul/v1/signAndSendTransaction',
    signMessageUrl: 'https://solflare.com/ul/v1/signMessage',
    keyParam: 'solflare_encryption_public_key'
  },
  {
    id: 'backpack',
    name: 'Backpack',
    connectUrl: 'https://backpack.app/ul/v1/connect',
    signTransactionUrl: 'https://backpack.app/ul/v1/signTransaction',
    signAndSendTransactionUrl: 'https://backpack.app/ul/v1/signAndSendTransaction',
    signMessageUrl: 'https://backpack.app/ul/v1/signMessage',
    keyParam: 'wallet_encryption_public_key'
  }
]

export function linkWalletById(id: string): LinkWallet | null {
  return LINK_WALLETS.find(wallet => wallet.id === id) ?? null
}

/** What the app must remember between leaving for the wallet and coming back. */
export interface PendingLink {
  /** The API session the answer will wait in. */
  sessionId: string
  /** What the app proves itself with when it polls. */
  pollToken: string
  walletId: string
  method: LinkMethod
  /** The dapp's secret half, base58. It never leaves this device. */
  secretKey: string
  /** The wallet's session token, once a connect has answered. */
  walletSession?: string
}

/** A wallet that has connected: the two things every later request needs. */
export interface LinkWalletSession {
  walletId: string
  address: string
  walletSession: string
  /** The wallet's encryption public key, base58, from the connect answer. */
  walletEncryptionKey: string
  /**
   * The secret half of the key pair the connect was made with, base58. Every
   * later request must come from that same key: the wallet's session is bound
   * to it, so a fresh pair per request would be refused.
   */
  dappSecretKey?: string
}

interface StoredLink {
  pending?: PendingLink & { at: number }
  sessions?: Record<string, LinkWalletSession>
}

// `globalThis.localStorage`: the browser has it, and a test can stand one in
// without a `window`.
function storage(): Storage | null {
  try {
    return globalThis.localStorage ?? null
  } catch {
    return null
  }
}

function readStored(): StoredLink {
  try {
    return (JSON.parse(storage()?.getItem(LINK_STORAGE_KEY) ?? '{}') ?? {}) as StoredLink
  } catch {
    return {}
  }
}

function writeStored(stored: StoredLink): void {
  storage()?.setItem(LINK_STORAGE_KEY, JSON.stringify(stored))
}

export function savePendingLink(pending: PendingLink): void {
  const stored = readStored()
  stored.pending = { ...pending, at: Date.now() }
  writeStored(stored)
}

export function pendingLink(): (PendingLink & { at: number }) | null {
  const pending = readStored().pending
  if (!pending?.secretKey || Date.now() - pending.at > LINK_TTL_MS) return null
  return pending
}

export function clearPendingLink(): void {
  const stored = readStored()
  delete stored.pending
  writeStored(stored)
}

export function saveWalletSession(session: LinkWalletSession): void {
  const stored = readStored()
  stored.sessions = { ...stored.sessions, [session.walletId]: session }
  writeStored(stored)
}

export function walletSession(walletId: string): LinkWalletSession | null {
  return readStored().sessions?.[walletId] ?? null
}

export function forgetWalletSession(walletId: string): void {
  const stored = readStored()
  if (!stored.sessions) return
  const { [walletId]: _gone, ...kept } = stored.sessions
  writeStored({ ...stored, sessions: kept })
}

/** A fresh key pair, with the secret kept for the answer's return. */
export function newLinkKeyPair(): { publicKey: Uint8Array, secretKey: string } {
  const pair = nacl.box.keyPair()
  return { publicKey: pair.publicKey, secretKey: encodeBase58(pair.secretKey) }
}

/** The key pair a connect was made with, which every later request reuses. */
export function sessionKeyPair(session: LinkWalletSession): { publicKey: Uint8Array, secretKey: string } | null {
  if (!session.dappSecretKey) return null
  const pair = nacl.box.keyPair.fromSecretKey(decodeBase58(session.dappSecretKey))
  return { publicKey: pair.publicKey, secretKey: session.dappSecretKey }
}

export interface LinkRequest {
  wallet: LinkWallet
  method: LinkMethod
  sessionId: string
  answerKey: string
  dappPublicKey: Uint8Array
  /** The secret half of the same pair, base58; a sign seals its payload to it. */
  dappSecretKey: string
  appUrl: string
  redirectUrl: string
  cluster: string
  /** For a transaction sign: the wire transaction, base58, as the wallets take it. */
  transaction?: string
  /** For a message sign: the message bytes, base58. */
  message?: string
  walletSession?: string
}

/**
 * The URL to open: a connect carries nothing but the app's public key, while a
 * sign carries its transaction and session encrypted to the wallet.
 */
export function buildLinkUrl(request: LinkRequest): string {
  const base = {
    connect: request.wallet.connectUrl,
    signTransaction: request.wallet.signTransactionUrl,
    signAndSendTransaction: request.wallet.signAndSendTransactionUrl,
    signMessage: request.wallet.signMessageUrl
  }[request.method]
  const url = new URL(base)
  url.searchParams.set('redirect_link', redirectUrlWith(request.redirectUrl, request))

  if (request.method === 'connect') {
    url.searchParams.set('dapp_encryption_public_key', encodeBase58(request.dappPublicKey))
    url.searchParams.set('app_url', request.appUrl)
    url.searchParams.set('cluster', request.cluster)
    return url.toString()
  }

  const wallet = walletSession(request.wallet.id)
  const walletKey = wallet?.walletEncryptionKey
  if (!walletKey) throw new Error('This wallet is not connected yet.')
  const session = request.walletSession ?? wallet?.walletSession
  if (!session) throw new Error('This wallet is not connected yet.')

  // The connect's own key pair, when the session kept it: the wallet ties its
  // session to that key and refuses a request sealed with any other.
  const pair = (wallet && sessionKeyPair(wallet))
    ?? { publicKey: request.dappPublicKey, secretKey: request.dappSecretKey }
  url.searchParams.set('dapp_encryption_public_key', encodeBase58(pair.publicKey))

  let body: Record<string, string>
  if (request.method === 'signMessage') {
    if (!request.message) throw new Error('A message sign needs a message.')
    body = { message: request.message, session, display: 'utf8' }
  } else {
    if (!request.transaction) throw new Error('A sign needs a transaction.')
    body = { transaction: request.transaction, session }
  }

  const payload = new TextEncoder().encode(JSON.stringify(body))
  const nonce = nacl.randomBytes(nacl.box.nonceLength)
  const shared = nacl.box.before(decodeBase58(walletKey), decodeBase58(pair.secretKey))
  const sealed = nacl.box.after(payload, nonce, shared)

  url.searchParams.set('payload', encodeBase58(sealed))
  url.searchParams.set('nonce', encodeBase58(nonce))
  return url.toString()
}

/** The redirect the wallet opens: our return page, with the session and its key. */
function redirectUrlWith(redirectUrl: string, request: LinkRequest): string {
  const url = new URL(redirectUrl)
  url.searchParams.set('s', request.sessionId)
  url.searchParams.set('k', request.answerKey)
  return url.toString()
}

export type LinkAnswer
  = | {
    kind: 'connect'
    address: string
    session: string
    /** The wallet's encryption public key, base58. */
    walletEncryptionKey: string
  }
  | { kind: 'signed', transaction: string }
  | { kind: 'sent', signature: string }
  /** A message signature, base58. */
  | { kind: 'signedMessage', signature: string }

/**
 * Opens the answer the wallet returned. `pending` is the request this app wrote
 * before it left, and it holds the only key that can read the answer.
 */
export function readLinkAnswer(
  search: string,
  pending: PendingLink
): LinkAnswer {
  const params = new URLSearchParams(search)
  const refused = params.get('errorMessage') ?? params.get('errorCode')
  if (refused) throw new Error(`The wallet refused: ${refused}`)

  const data = params.get('data')
  const nonce = params.get('nonce')
  if (!data || !nonce) throw new Error('The answer is missing a part.')

  const wallet = linkWalletById(pending.walletId)
  if (!wallet) throw new Error('The pending request names an unknown wallet.')

  // A connect answer carries the wallet's encryption key; a sign answer relies
  // on the one the connect stored.
  const fromAnswer = params.get(wallet.keyParam)
  const walletKey = fromAnswer ?? walletSession(wallet.id)?.walletEncryptionKey
  if (!walletKey) throw new Error('The answer is missing the wallet’s key.')

  const shared = nacl.box.before(decodeBase58(walletKey), decodeBase58(pending.secretKey))
  const opened = nacl.box.open.after(decodeBase58(data), decodeBase58(nonce), shared)
  if (!opened) throw new Error('The answer could not be opened with this app’s key.')

  const payload = JSON.parse(new TextDecoder().decode(opened)) as {
    public_key?: string
    session?: string
    transaction?: string
    signature?: string
  }

  if (pending.method === 'connect') {
    if (!payload.public_key || !payload.session) {
      throw new Error('The answer has no address in it.')
    }
    return {
      kind: 'connect',
      address: payload.public_key,
      session: payload.session,
      walletEncryptionKey: walletKey
    }
  }
  if (pending.method === 'signTransaction') {
    if (!payload.transaction) throw new Error('The answer has no signed transaction.')
    return { kind: 'signed', transaction: payload.transaction }
  }
  if (!payload.signature) throw new Error('The answer has no signature.')
  if (pending.method === 'signMessage') return { kind: 'signedMessage', signature: payload.signature }
  return { kind: 'sent', signature: payload.signature }
}
