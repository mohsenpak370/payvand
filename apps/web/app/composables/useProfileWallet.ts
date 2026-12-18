import type { Ref } from 'vue'
import { useWalletLinking } from './useWalletLinking'

interface UseProfileWalletOptions {
  /** The wallet the account currently signs in with. */
  linkedWallet: Readonly<Ref<string | null>>
  /** Re-read the history once a link or unlink changes whose payments they are. */
  onWalletChanged: () => Promise<void>
}

/**
 * Attaching and detaching the wallet that signs this account in. Linking asks
 * for one signature over a challenge; unlinking only needs the signed-in
 * account, because the email and password keep working either way.
 *
 * The connect-and-link workflow itself lives in useWalletLinking, shared with
 * WalletConnect so every page links a wallet the same way.
 */
export function useProfileWallet({
  linkedWallet,
  onWalletChanged
}: UseProfileWalletOptions) {
  const { t } = useI18n()
  const route = useRoute()
  const { walletLinkTicket } = useWalletAuth()
  const { selectedWallet } = useSolanaWallets()
  const {
    publicKey,
    connected,
    connecting,
    canSignIn,
    signing,
    switchNeeded,
    linking,
    linkFailure,
    linkWalletNow,
    noteWalletPick,
    connectAndLink
  } = useWalletLinking({ linkedWallet, onLinked: onWalletChanged })
  const {
    disconnecting: unlinking,
    failure: unlinkFailure,
    blocked: unlinkBlocked,
    disconnectNow
  } = useWalletDisconnect()

  /** The wallet that is connected, as the page names it. */
  const walletName = computed(() => selectedWallet.value?.name ?? '')

  /**
   * Whether this wallet can be reopened in its own browser, which is the only
   * place an iOS wallet can sign in to link.
   */
  const canOpenInWallet = computed(() => {
    const wallet = selectedWallet.value
    if (!wallet || typeof window === 'undefined') return false
    return !!walletBrowserLink(wallet, window.location.href, window.location.origin)
  })

  const openingInWallet = ref(false)

  /**
   * Hands the link to the wallet's own browser.
   *
   * That browser has no session of this app, so it cannot link as this account.
   * The page it opens carries a one-time ticket instead, and finishes the link
   * with one signature from the wallet. The person comes back here, and the
   * account is re-read when this page is in front again.
   *
   * The installed iPhone app passes the wallet just picked: it never connects
   * one, so nothing is selected.
   */
  async function openInWalletNow(picked?: { name?: string }) {
    const wallet = picked ?? selectedWallet.value
    if (!wallet || typeof window === 'undefined') return

    linkFailure.value = ''
    openingInWallet.value = true
    try {
      const { ticket } = await walletLinkTicket()
      const page = `${window.location.origin}/link?ticket=${encodeURIComponent(ticket)}`
      const link = walletBrowserLink(wallet, page, window.location.origin)
      if (!link) {
        openingInWallet.value = false
        return
      }
      // The wallet app takes over from here; this tab stays where it is.
      window.location.assign(link)
    } catch (error) {
      linkFailure.value = apiErrorMessage(error, t('profile.linkFailure'))
      openingInWallet.value = false
    }
  }

  /** Fresh signups arrive as /profile?welcome=1 with this nudge to answer. */
  const showWelcome = computed(
    () => route.query.welcome === '1' && !linkedWallet.value
  )

  /**
   * The profile's own control: it removes the account's linked wallet, then
   * ends this browser's connection. The shared disconnect action guards an
   * open allowance first.
   */
  async function unlinkWalletNow() {
    const wasLinked = !!linkedWallet.value
    await disconnectNow({ unlinkLinked: true })
    if (wasLinked && !linkedWallet.value) await onWalletChanged()
  }

  return {
    publicKey,
    connected,
    connecting,
    canSignIn,
    signing,
    linkedWallet,
    showWelcome,
    switchNeeded,
    walletName,
    canOpenInWallet,
    openingInWallet,
    openInWalletNow,
    linkFailure,
    linking,
    unlinkFailure,
    unlinkBlocked,
    unlinking,
    linkWalletNow,
    noteWalletPick,
    connectAndLink,
    unlinkWalletNow
  }
}
