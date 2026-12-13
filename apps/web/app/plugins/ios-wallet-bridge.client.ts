/**
 * iOS connects through a deep link: the wallet app opens our page again with
 * the answer in the URL. iOS opens that page in the default browser, often as
 * a new tab, but the library keeps what the answer belongs to
 * (`vue-solana:ios-wallet:*`) in `sessionStorage`, which belongs to one tab.
 * So the new tab finds nothing, drops the answer, and the tab that started the
 * connect keeps waiting.
 *
 * This copies those keys to `localStorage` as the app leaves for the wallet,
 * and puts them back in `sessionStorage` in the tab that comes back.
 *
 * It only helps when the answer lands in the same browser: Safari started,
 * Safari returned. A connect started in Chrome returns in Safari, whose
 * storage is separate, and no storage trick can cross that. Then this does
 * nothing, and the connect behaves as it did before this file existed.
 *
 * The keys and the answer's parameters are copied from `@vue-solana/core`
 * 4.14.0: `vue-solana:ios-wallet:pending` and
 * `vue-solana:ios-wallet:session:<walletId>`. Keys are matched by that
 * namespace, so a renamed key still travels and a moved namespace only turns
 * the copy off.
 *
 * `order: -30` runs this before `@vue-solana/nuxt`'s plugin, added with
 * `order: -10`, which clears the answer's parameters once it reads them.
 */
import { noteWalletReturnLost } from '~/composables/useWalletReturnNotice'

const NAMESPACE = 'vue-solana:ios-wallet:'
const MIRROR = 'payvand:ios-wallet'
/** Longer than the library's ten-minute request life, so a stale one is not used. */
const MIRROR_LIFE_MS = 15 * 60 * 1000

/** The query parameters a wallet's answer carries (the library's own list). */
const CALLBACK_PARAMS = [
  'data',
  'nonce',
  'errorCode',
  'errorMessage',
  'phantom_encryption_public_key',
  'solflare_encryption_public_key',
  'wallet_encryption_public_key'
]

interface Mirror {
  at: number
  keys: Record<string, string>
}

function returningFromWallet(): boolean {
  const url = new URL(window.location.href)
  return CALLBACK_PARAMS.some(param => url.searchParams.has(param))
}

/** Puts the carried keys back, once, in the tab that comes back. */
function restore(): void {
  if (!returningFromWallet()) return
  try {
    const raw = window.localStorage.getItem(MIRROR)
    if (!raw) return
    window.localStorage.removeItem(MIRROR)
    const saved = JSON.parse(raw) as Mirror
    if (!saved || Date.now() - saved.at > MIRROR_LIFE_MS) return
    for (const [key, value] of Object.entries(saved.keys)) {
      if (key.startsWith(NAMESPACE) && !window.sessionStorage.getItem(key)) {
        window.sessionStorage.setItem(key, value)
      }
    }
  } catch {
    // A mirror this version cannot read is no worse than no mirror at all.
  }
}

/** Called as the app leaves for the wallet; the return tab reads it. */
function keep(): void {
  try {
    const keys: Record<string, string> = {}
    for (let index = 0; index < window.sessionStorage.length; index++) {
      const key = window.sessionStorage.key(index)
      if (!key?.startsWith(NAMESPACE)) continue
      keys[key] = window.sessionStorage.getItem(key) ?? ''
    }
    if (Object.keys(keys).length === 0) {
      window.localStorage.removeItem(MIRROR)
      return
    }
    const mirror: Mirror = { at: Date.now(), keys }
    window.localStorage.setItem(MIRROR, JSON.stringify(mirror))
  } catch {
    // A full or blocked storage only means this tab finishes the connect alone.
  }
}

// The module runs when the client entry imports it, before any plugin setup.
restore()

/**
 * Whether this tab came back with an answer and has no request to finish it:
 * no copy was carried over, and none was here. The library will drop the
 * answer, so the page says the connection did not complete.
 */
function answerWithoutRequest(): boolean {
  if (!returningFromWallet()) return false
  // Plan 0022, Phase 1: the probe's return page posts the answer to the API on
  // purpose, so the notice would be wrong there. Delete with the probe.
  if (window.location.pathname.startsWith('/wallet/return')) return false
  for (let index = 0; index < window.sessionStorage.length; index++) {
    if (window.sessionStorage.key(index)?.startsWith(NAMESPACE)) return false
  }
  return true
}

if (answerWithoutRequest()) noteWalletReturnLost()

export default defineNuxtPlugin({
  name: 'ios-wallet-bridge',
  order: -30,
  setup() {
    window.addEventListener('pagehide', keep)
    document.addEventListener('visibilitychange', () => {
      if (document.visibilityState === 'hidden') keep()
    })
  }
})
