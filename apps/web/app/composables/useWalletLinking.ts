import type { Ref } from 'vue'
import { useWaitForVisible } from './useWaitForVisible'

interface UseWalletLinkingOptions {
  /** The wallet the account currently names, or null. */
  linkedWallet: Readonly<Ref<string | null>>
  /** False while no account is signed in yet (the session may restore after load). */
  enabled?: Readonly<Ref<boolean>>
  /** Runs once the account names the new wallet. */
  onLinked?: () => Promise<void> | void
}

/**
 * Linking a wallet to the signed-in account, shared by every page that
 * connects one.
 *
 * Connecting and linking are one action, the same way everywhere: picking a
 * wallet on a signed-in page connects it and, when the account has no linked
 * wallet yet, links it with one Sign In With Solana signature. Linking asks for
 * one signature over a challenge; it authorises no transaction. A wallet that
 * needs a fresh tap for every request (Android's Mobile Wallet Adapter) links
 * in the same tap that connected it, through the one-visit sign-in.
 *
 * A wallet that reconnects on its own when the page loads is not picked, so it
 * never signs by itself; the page's link button does that instead. An account
 * that already names a wallet keeps it until the person asks to switch, and a
 * wallet that cannot sign in is left to the page's own guidance.
 */
export function useWalletLinking({
  linkedWallet,
  enabled,
  onLinked
}: UseWalletLinkingOptions) {
  const { t } = useI18n()
  const { linkWallet } = useWalletAuth()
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

  const signedIn = computed(() => enabled?.value ?? true)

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
    if (!signedIn.value) return
    if (linking.value) return
    if (!(await waitForPageVisible())) return
    if (!publicKey.value) return

    linkFailure.value = ''
    linking.value = true
    try {
      const proof = await prove('link')
      await linkWallet(proof.address, proof.signature, proof.nonce)
      // The wallet now belongs to the account: the feed becomes available.
      await onLinked?.()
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
    if (!signedIn.value) return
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
    () => signedIn.value && (!linkedWallet.value || switchNeeded.value),
    (needed) => {
      if (typeof window === 'undefined') return
      if (needed) void prepareSignIn('link')
      else releaseSignIn('link')
    },
    { immediate: true }
  )

  /**
   * Connects and links a picked wallet in one visit when it needs a tap per
   * request. It returns true when it took the wallet, and false to leave the
   * plain connect to the caller.
   */
  async function connectAndLink(wallet: Parameters<typeof walletSignsInOnConnect>[0]): Promise<boolean> {
    if (!signedIn.value) return false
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
      await onLinked?.()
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

  return {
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
  }
}
