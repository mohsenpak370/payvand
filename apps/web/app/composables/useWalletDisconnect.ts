/**
 * Disconnecting a wallet that signs this account in also removes it from the
 * account, so the button the person clicks is the action they expect: connect
 * links the wallet, disconnect unlinks it.
 *
 * `disconnectNow()` unlinks only when the connected wallet is the linked one.
 * `disconnectNow({ unlinkLinked: true })` unlinks the account's linked wallet
 * whatever is connected; the profile card uses that, because its button is the
 * account's own control.
 *
 * Unlink can be refused while a monthly allowance is open, or when the chain
 * cannot be read. In that case nothing is detached and the wallet stays
 * connected, and `failure` says why.
 */
export function useWalletDisconnect() {
  const { t } = useI18n()
  const { user, unlinkWallet } = useAuth()
  const { publicKey, disconnect } = useSolanaWallet()
  const { selectWallet } = useSolanaWallets()

  const linkedWallet = computed(() => user.value?.wallet ?? null)

  const disconnecting = ref(false)
  const failure = ref('')

  async function disconnectNow(
    options: { unlinkLinked?: boolean } = {}
  ): Promise<void> {
    const unlinks = options.unlinkLinked
      ? !!linkedWallet.value
      : !!linkedWallet.value && !!publicKey.value && publicKey.value === linkedWallet.value

    if (unlinks) {
      const confirmed = window.confirm(t('profile.unlinkConfirm'))
      if (!confirmed) return
    }

    failure.value = ''
    disconnecting.value = true
    try {
      if (unlinks) await unlinkWallet()
    } catch (error) {
      failure.value = apiErrorMessage(error, t('profile.unlinkFailure'))
      disconnecting.value = false
      return
    }

    // The account no longer names the wallet: end this browser's connection
    // too, and drop the saved choice so a reload cannot restore it.
    try {
      await disconnect()
    } catch {
      // A wallet adapter can refuse to close; the account is still detached.
    } finally {
      selectWallet(null)
      disconnecting.value = false
    }
  }

  return { disconnecting, failure, disconnectNow }
}
