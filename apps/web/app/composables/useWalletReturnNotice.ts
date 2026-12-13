/**
 * A wallet answered a connect in a tab that has no request to finish it.
 *
 * iOS often brings the answer back in a different tab, and the wallet library
 * keeps the request in `sessionStorage`, which belongs to one tab. The bridge
 * plugin copies that request over when it can
 * (`plugins/ios-wallet-bridge.client.ts`); when it cannot, the answer can never
 * complete, and the wallet list says so instead of looking merely disconnected.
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
