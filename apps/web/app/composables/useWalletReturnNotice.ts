/**
 * A wallet answered a connect in a browser that has no request to finish it.
 *
 * Since `@vue-solana` 4.17.0 the library keeps the pending request and the
 * session in `localStorage`, so a return in the same browser completes and the
 * waiting tab hears about it through the storage event. A connect started in
 * one browser and answered in another (Chrome to Safari) still has separate
 * storage; `plugins/ios-wallet-bridge.client.ts` notes that case, and the
 * wallet list says so instead of looking merely disconnected.
 */
const lost = ref(false)

/** Called once at boot by the bridge plugin, before the library reads the URL. */
export function noteWalletReturnLost() {
  lost.value = true
}

export function useWalletReturnNotice() {
  return {
    lost,
    /** A new pick, or a connection, answers the notice. */
    forget() {
      lost.value = false
    }
  }
}
