/**
 * iOS wallet deep links return to the app in a tab, or a browser, that did
 * not start the connect. Since @vue-solana 4.17.0 the library keeps the
 * pending request and the session in `localStorage`, so a return in the same
 * browser completes there and the tab that started the connect hears about it
 * through the storage event.
 *
 * It cannot cross two browsers: a connect started in Chrome returns in Safari,
 * whose storage is separate. The answer then has no pending request to finish
 * it, and the library drops it. This plugin runs before the library plugin
 * (`order: -10` clears the callback parameters during bootstrap), asks the
 * library whether this URL carries a wallet answer, and notes that the answer
 * has no request when none is stored. The wallet list then says the connection
 * did not complete instead of looking merely disconnected.
 */
import {
  hasIosWalletCallbackParams,
  isSolanaIosBrowserWalletSupported
} from '@vue-solana/core/ios-wallet-discovery'
import { noteWalletReturnLost } from '~/composables/useWalletReturnNotice'

/** The library's per-wallet pending request keys, in shared storage. */
const PENDING_PREFIX = 'vue-solana:ios-wallet:pending:'

/**
 * Whether this tab came back with an answer and has no request to finish it:
 * no pending request is stored here. The library will drop the answer, so the
 * page says the connection did not complete.
 */
function answerWithoutRequest(): boolean {
  if (!isSolanaIosBrowserWalletSupported()) return false
  if (!hasIosWalletCallbackParams(new URL(window.location.href))) return false
  // Plan 0022: the return page posts the answer to the API on purpose, so the
  // notice would be wrong there.
  if (window.location.pathname.startsWith('/wallet/return')) return false
  try {
    for (let index = 0; index < window.localStorage.length; index++) {
      if (window.localStorage.key(index)?.startsWith(PENDING_PREFIX)) return false
    }
  } catch {
    // Blocked storage cannot hold a request either, so the answer is lost.
  }
  return true
}

export default defineNuxtPlugin({
  name: 'ios-wallet-bridge',
  order: -30,
  setup() {
    if (answerWithoutRequest()) noteWalletReturnLost()
  }
})
