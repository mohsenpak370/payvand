import { relayedWalletSigningOn } from '~/composables/useLinkWallet'
import { restoreMirroredSession } from '~/utils/walletLinkMirror'

/**
 * Behind `NUXT_PUBLIC_RELAYED_WALLET_SIGNING`: put a deep-link wallet's session back where
 * vue-solana reads it before the library's auto-connect looks, so a reopened
 * installed app shows the wallet it connected last time (plan 0022, Phase 4).
 */
export default defineNuxtPlugin({
  name: 'wallet-link',
  enforce: 'pre',
  setup() {
    if (relayedWalletSigningOn()) restoreMirroredSession()
  }
})
