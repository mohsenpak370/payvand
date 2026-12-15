import type { Ref } from 'vue'
import { useWaitForVisible } from './useWaitForVisible'

interface UseProfileWalletOptions {
  /** The wallet the account currently signs in with. */
  linkedWallet: Readonly<Ref<string | null>>
  /** Re-read the history once a link or unlink changes whose payments they are. */
  onWalletChanged: () => Promise<void>
}

/**
 * Attaching and detaching the wallet that signs this account in. Linking asks
 * for one signature over a challenge; unlinking only needs the account's own
 * confirmation, because the email and password keep working either way.
 */
export function useProfileWallet({
  linkedWallet,
  onWalletChanged
}: UseProfileWalletOptions) {
  const { t } = useI18n()
  const route = useRoute()
  const { walletChallenge, linkWallet, walletLinkTicket } = useAuth()
  const { publicKey, connected, connecting, canSignMessage } = useSolanaWallet()
  const { execute: signMessage, loading: signing } = useSolanaSignMessage()
  const { selectedWallet } = useSolanaWallets()
  const {
    disconnecting: unlinking,
    failure: unlinkFailure,
    disconnectNow
  } = useWalletDisconnect()

  /** The wallet that is connected, as the page names it. */
  const walletName = computed(() => selectedWallet.value?.name ?? '')

  /**
   * Whether this wallet can be reopened in its own browser, which is the only
   * place an iOS wallet can sign the linking message.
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
   * with one signature from the wallet. The person comes back to this tab and
   * reloads.
   */
  async function openInWalletNow() {
    const wallet = selectedWallet.value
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

  /** A connected wallet that is not the linked one can replace it. */
  const switchNeeded = computed(
    () =>
      connected.value
      && !!publicKey.value
      && !!linkedWallet.value
      && publicKey.value !== linkedWallet.value
  )

  const linkFailure = ref('')
  const linking = ref(false)
  const waitForPageVisible = useWaitForVisible()

  async function linkWalletNow() {
    if (!(await waitForPageVisible())) return
    const address = publicKey.value
    if (!address) return

    linkFailure.value = ''
    linking.value = true
    try {
      const issued = await walletChallenge(address, 'link')
      const result = await signMessage(new TextEncoder().encode(issued.message))
      await linkWallet(address, base58Encode(result.signature))
      // The wallet now belongs to the account: the feed becomes available.
      await onWalletChanged()
    } catch (error) {
      linkFailure.value = apiErrorMessage(error, t('profile.linkFailure'))
    } finally {
      linking.value = false
    }
  }

  /**
   * True only after the person picks a wallet on this page.
   *
   * A wallet that reconnects on its own when the page loads is not picked, so
   * it never signs by itself; it waits for the link button instead.
   */
  const pickedHere = ref(false)

  /**
   * A wallet the person picks on this page links itself once it connects.
   *
   * Connecting only hands the app an address; the link is the one signature
   * that proves the wallet belongs to the account. Joining the two removes the
   * second click, not the signature, so a wallet that cannot sign messages, or
   * a wallet connected while a different one is already linked, is left to the
   * buttons.
   */
  async function linkAfterPick() {
    if (!pickedHere.value) return
    if (!connected.value || !publicKey.value || !canSignMessage.value) return
    if (linkedWallet.value || linking.value) return
    // One signature for one pick: clearing the flag first stops a second watch
    // from asking again.
    pickedHere.value = false
    await linkWalletNow()
  }

  watch([connected, publicKey, canSignMessage], () => void linkAfterPick())

  // A link from the button, or a switch, answers the pick too: nothing is left
  // to do, so a later connection must not link by itself.
  watch(linkedWallet, (linked) => {
    if (linked) pickedHere.value = false
  })

  /** The wallet list calls this when the person chooses a wallet. */
  function noteWalletPick() {
    pickedHere.value = true
    void linkAfterPick()
  }

  /**
   * The profile's own control: it removes the account's linked wallet, then
   * ends this browser's connection. The shared action keeps one confirm and one
   * allowance check for every page.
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
    canSignMessage,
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
    unlinking,
    linkWalletNow,
    noteWalletPick,
    unlinkWalletNow
  }
}
