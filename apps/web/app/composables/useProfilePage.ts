import { useProfileAllowance } from './useProfileAllowance'
import { useProfileTransactions } from './useProfileTransactions'
import { useProfileWallet } from './useProfileWallet'

/**
 * The profile page's cards, wired once.
 *
 * This function only coordinates: it owns the linked wallet the other cards
 * follow, passes the history refresh to the wallet actions that change it, and
 * hands the page one flat API. Each card's own fetching and derived state lives
 * in its composable.
 */
export function useProfilePage() {
  const { user, myTransactions } = useAuth()
  const linkedWallet = computed(() => user.value?.wallet ?? null)

  const transactions = useProfileTransactions({ linkedWallet, myTransactions })
  const wallet = useProfileWallet({
    linkedWallet,
    onWalletChanged: transactions.refreshTransactions
  })
  const allowance = useProfileAllowance({
    linkedWallet,
    publicKey: wallet.publicKey
  })

  /**
   * Whether unlink is off, and why: `pending` while the allowance is read,
   * `blocked` when it is still open or could not be read, `allowed` otherwise.
   * One value, so the disabled button and its warning cannot disagree.
   */
  const unlinkBlock = computed<'allowed' | 'pending' | 'blocked'>(() => {
    if (allowance.budgetLoading.value) return 'pending'
    if (!allowance.allowanceChecked.value || allowance.hasBudget.value) return 'blocked'
    return 'allowed'
  })

  return {
    user,
    ...wallet,
    ...allowance,
    ...transactions,
    unlinkBlock
  }
}
