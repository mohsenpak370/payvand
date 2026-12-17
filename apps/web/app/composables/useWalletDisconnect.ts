import type { Address } from '@vue-solana/nuxt/kit'
import { httpStatus } from '~/utils/httpStatus'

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
 * Every wallet this action will detach is read first, linked to the account or
 * not: a wallet with an open allowance is never disconnected, because only
 * that wallet can close the allowance and get its pot back. The API refuses an
 * open-allowance unlink as a backstop; a plain disconnect has no API call, so
 * the client check is the only guard there. When the allowance read fails, the
 * disconnect stops too rather than treat an unread wallet as empty. A
 * disconnect does not ask for a second confirmation.
 */
export function useWalletDisconnect() {
  const { t } = useI18n()
  const { user } = useAuth()
  const { unlinkWallet } = useWalletAuth()
  const { publicKey, disconnect } = useSolanaWallet()
  const { selectWallet } = useSolanaWallets()
  const budgetApi = useBudget()
  const cluster = useRuntimeConfig().public.cluster as string
  const currencies = currenciesForCluster(cluster)

  const linkedWallet = computed(() => user.value?.wallet ?? null)

  const disconnecting = ref(false)
  const failure = ref('')
  const blocked = ref(false)

  async function hasOpenAllowance(address: Address): Promise<boolean> {
    const mints = currencies
      .filter(currency => currency !== 'sol')
      .map(currency => mintForCurrency(currency, cluster))
      .filter((mint): mint is Address => Boolean(mint))
    const [sol, ...tokens] = await Promise.all([
      budgetApi.loadBudget(address, { force: true }),
      ...mints.map(mint => budgetApi.loadTokenBudget(address, mint, { force: true }))
    ])
    return Boolean(sol || tokens.some(Boolean))
  }

  async function disconnectNow(
    options: { unlinkLinked?: boolean } = {}
  ): Promise<void> {
    const unlinks = options.unlinkLinked
      ? !!linkedWallet.value
      : !!linkedWallet.value && !!publicKey.value && publicKey.value === linkedWallet.value

    failure.value = ''
    blocked.value = false
    disconnecting.value = true
    try {
      // Every wallet this action closes: the connected one, and the linked one on unlink.
      const addresses = new Set<Address>()
      if (publicKey.value) addresses.add(publicKey.value as Address)
      if (unlinks && linkedWallet.value) addresses.add(linkedWallet.value as Address)
      for (const address of addresses) {
        if (await hasOpenAllowance(address)) {
          blocked.value = true
          failure.value = t('profile.unlinkBlocked')
          disconnecting.value = false
          return
        }
      }
      if (unlinks) await unlinkWallet()
    } catch (error) {
      if (httpStatus(error) === 409) {
        blocked.value = true
        failure.value = t('profile.unlinkBlocked')
      } else {
        failure.value = apiErrorMessage(error, t('profile.unlinkFailure'))
      }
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

  return { disconnecting, failure, blocked, disconnectNow }
}
