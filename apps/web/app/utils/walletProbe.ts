/**
 * Plan 0022, Phase 1 probe: a real wallet connect, small enough to delete.
 *
 * It makes the key pair, builds the wallet's own deep link, and opens the answer
 * the wallet returns. It exists to prove one thing on an iPhone: an answer posted
 * in Safari is read by the installed app. Nothing here is wired into the app's
 * wallet, and the whole file goes away when Phase 3 replaces it, together with
 * `pages/wallet/probe.vue`, `pages/wallet/return.vue` and
 * the API's `wallet/probe.rs`.
 */
import nacl from 'tweetnacl'

export const PROBE_STORAGE_KEY = 'payvand.wallet.probe'
/** A connect answer is useless after the wallet forgets the request. */
const PROBE_TTL_MS = 10 * 60 * 1000

// Base58, kept here so the probe stands alone: the wallet's own alphabet.
const ALPHABET = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'

function encodeBytes(bytes: Uint8Array): string {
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

function decodeBytes(text: string): Uint8Array {
  let value = 0n
  for (const char of text) {
    const index = ALPHABET.indexOf(char)
    if (index < 0) throw new Error(`${char} is not a base58 character`)
    value = value * 58n + BigInt(index)
  }
  const bytes: number[] = []
  while (value > 0n) {
    bytes.unshift(Number(value % 256n))
    value /= 256n
  }
  let zeros = 0
  while (zeros < text.length && text[zeros] === '1') zeros++
  return new Uint8Array([...new Array<number>(zeros).fill(0), ...bytes])
}

export interface ProbeWallet {
  id: string
  name: string
  connectUrl: string
  /** The query parameter the wallet puts its encryption public key in. */
  keyParam: string
}

export const PROBE_WALLETS: ProbeWallet[] = [
  {
    id: 'phantom',
    name: 'Phantom',
    connectUrl: 'https://phantom.app/ul/v1/connect',
    keyParam: 'phantom_encryption_public_key'
  },
  {
    id: 'solflare',
    name: 'Solflare',
    connectUrl: 'https://solflare.com/ul/v1/connect',
    keyParam: 'solflare_encryption_public_key'
  },
  {
    id: 'backpack',
    name: 'Backpack',
    connectUrl: 'https://backpack.app/ul/v1/connect',
    keyParam: 'wallet_encryption_public_key'
  }
]

interface PendingProbe {
  walletId: string
  /** The dapp's secret half, base58. The app keeps it; the server never sees it. */
  secretKey: string
  at: number
}

export interface ProbeAnswer {
  address: string
  session: string
}

/**
 * Writes the pending request to `localStorage` — not `sessionStorage`, which a
 * killed app loses — and returns the wallet URL to open.
 */
export function startProbe(
  wallet: ProbeWallet,
  appUrl: string,
  redirectUrl: string,
  cluster: string
): string {
  const pair = nacl.box.keyPair()
  const pending: PendingProbe = {
    walletId: wallet.id,
    secretKey: encodeBytes(pair.secretKey),
    at: Date.now()
  }
  localStorage.setItem(PROBE_STORAGE_KEY, JSON.stringify(pending))

  const url = new URL(wallet.connectUrl)
  url.searchParams.set('app_url', appUrl)
  url.searchParams.set('dapp_encryption_public_key', encodeBytes(pair.publicKey))
  url.searchParams.set('cluster', cluster)
  url.searchParams.set('redirect_link', redirectUrl)
  return url.toString()
}

/** The pending request this app wrote, or null when there is none or it is old. */
export function pendingProbe(): PendingProbe | null {
  const raw = localStorage.getItem(PROBE_STORAGE_KEY)
  if (!raw) return null
  try {
    const pending = JSON.parse(raw) as PendingProbe
    if (!pending?.secretKey || Date.now() - pending.at > PROBE_TTL_MS) return null
    return pending
  } catch {
    return null
  }
}

export function clearProbe(): void {
  localStorage.removeItem(PROBE_STORAGE_KEY)
}

/** The address's first and last four characters, for a line of text. */
export function shortenAddress(address: string): string {
  return address.length <= 12 ? address : `${address.slice(0, 4)}…${address.slice(-4)}`
}

/**
 * Opens the wallet's answer with the key this app kept. The wallet encrypted it
 * to the public half of that pair, so nothing else can read it.
 */
export function readProbeAnswer(search: string, pending: PendingProbe): ProbeAnswer {
  const params = new URLSearchParams(search)
  const refused = params.get('errorMessage') || params.get('errorCode')
  if (refused) throw new Error(`The wallet refused: ${refused}`)

  const wallet = PROBE_WALLETS.find(entry => entry.id === pending.walletId)
  if (!wallet) throw new Error('The pending request names a wallet this page does not know.')

  const data = params.get('data')
  const nonce = params.get('nonce')
  const walletKey = params.get(wallet.keyParam)
  if (!data || !nonce || !walletKey) throw new Error('The answer is missing a part.')

  const shared = nacl.box.before(decodeBytes(walletKey), decodeBytes(pending.secretKey))
  const opened = nacl.box.open.after(decodeBytes(data), decodeBytes(nonce), shared)
  if (!opened) throw new Error('The answer could not be opened with this app’s key.')

  const payload = JSON.parse(new TextDecoder().decode(opened)) as {
    public_key?: string
    session?: string
  }
  if (!payload.public_key) throw new Error('The answer has no address in it.')
  return { address: payload.public_key, session: payload.session ?? '' }
}
