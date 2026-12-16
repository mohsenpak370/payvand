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
 * for one signature over a challenge; unlinking only needs the signed-in
 * account, because the email and password keep working either way.
 */
export function useProfileWallet({
  linkedWallet,
  onWalletChanged
}: UseProfileWalletOptions) {
  const { t } = useI18n()
  const route = useRoute()
  const { linkWallet, walletLinkTicket } = useWalletAuth()
  const { publicKey, connected, connecting } = useSolanaWallet()
  const { selectedWallet } = useSolanaWallets()
  const {
    canSignIn,
    prepare: prepareSignIn,
    release: releaseSignIn,
    connectInput,
    sign,
    prove,
    signingIn: signing
  } = useWalletSignIn()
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

  /**
   * Links the connected wallet: one sign-in that proves it is yours. The proof
   * names the address the wallet signed in as, which is the one linked.
   */
  async function linkWalletNow() {
    if (linking.value) return
    if (!(await waitForPageVisible())) return
    if (!publicKey.value) return

    linkFailure.value = ''
    linking.value = true
    try {
      const proof = await prove('link')
      await linkWallet(proof.address, proof.signature, proof.nonce)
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
  let pickedHere = false

  /**
   * A wallet the person picks on this page links itself once it connects.
   *
   * Connecting only hands the app an address; the link is the one sign-in
   * that proves the wallet belongs to the account. Joining the two removes the
   * second click, not the signature, so a wallet that cannot sign in, or a
   * wallet connected while a different one is already linked, is left to the
   * buttons. So is a wallet that needs a tap for every request.
   */
  async function linkAfterPick() {
    if (!pickedHere) return
    if (!connected.value || !publicKey.value || !canSignIn.value) return
    // A wallet that needs a fresh tap for each request (Android's Mobile Wallet
    // Adapter) cannot be opened from here, after the connect: the browser drops
    // the request and the adapter reports that no wallet is installed. Its
    // "Link this wallet" button asks for the signature from a tap instead.
    if (
      linkedWallet.value
      || linking.value
      || walletNeedsTapPerRequest(selectedWallet.value?.name)
    ) {
      pickedHere = false
      return
    }
    // One signature for one pick: clearing the flag first stops a second watch
    // from asking again.
    pickedHere = false
    await linkWalletNow()
  }

  watch([connected, publicKey, canSignIn], () => void linkAfterPick())

  /**
   * While a wallet can still be linked or switched, keep sign-in fields ready,
   * so a tap on an Android wallet opens it at once instead of waiting for the
   * API first. Once the link is done and nothing waits to replace it, stop.
   */
  watch(
    () => !linkedWallet.value || switchNeeded.value,
    (needed) => {
      if (typeof window === 'undefined') return
      if (needed) void prepareSignIn('link')
      else releaseSignIn('link')
    },
    { immediate: true }
  )

  /**
   * The wallet list hands a picked wallet here before it connects it.
   *
   * A wallet that needs a tap per request (Android's Mobile Wallet Adapter)
   * connects and signs the link in one visit through Sign In With Solana, the
   * only way both fit in the tap that picked it. It returns true when it took
   * the wallet, and false to leave the plain connect to the list: any other
   * wallet, an account that already has one linked (switching keeps its own
   * button), an API that would not issue the fields, or a wallet whose
   * sign-in already failed on this page.
   *
   * A pick while a link is under way is swallowed (true): a plain connect then
   * would open the wallet a second time over the first request.
   */
  async function connectAndLink(wallet: Parameters<typeof walletSignsInOnConnect>[0]): Promise<boolean> {
    if (linking.value) return true
    if (!walletSignsInOnConnect(wallet) || linkedWallet.value) return false

    // Busy before the first await, so a second tap meets the guard above.
    linking.value = true
    // A new pick: whatever went wrong with the last one is no longer news.
    linkFailure.value = ''
    const input = await connectInput('link')
    if (!input) {
      linking.value = false
      return false
    }

    // This pick is handled here; the watch must not ask for a second signature.
    pickedHere = false
    try {
      const proof = await sign(input)
      await linkWallet(proof.address, proof.signature, proof.nonce)
      await onWalletChanged()
    } catch (error) {
      linkFailure.value = apiErrorMessage(error, t('profile.linkFailure'))
    } finally {
      linking.value = false
    }
    return true
  }

  /** The wallet list calls this when the person chooses a wallet. */
  function noteWalletPick() {
    pickedHere = true
  }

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
