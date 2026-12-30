import { address, type Address } from '@vue-solana/nuxt/kit'
import type { SupportedCurrency } from './usePaymentApi'
import { useCheckoutBudget } from './useCheckoutBudget'
import { useCheckoutChain } from './useCheckoutChain'
import { useCheckoutCosts } from './useCheckoutCosts'
import { useCheckoutDiscount } from './useCheckoutDiscount'
import { useCheckoutEligibility } from './useCheckoutEligibility'
import { useCheckoutInvoice } from './useCheckoutInvoice'
import { useCheckoutLoader } from './useCheckoutLoader'
import { useCheckoutPayment } from './useCheckoutPayment'
import { useCheckoutState } from './useCheckoutState'
import { rentMinimum } from './rents'
import { useWalletSignAndSendTransaction, useWalletSignTransactions } from './useWalletSignTransaction'

/**
 * Resolves an invoice from the shared link and carries it to payment.
 *
 * The three ways to pay are deliberately separate states rather than one button
 * with a fallback chain, because each one needs the buyer to do something
 * different — nothing, approve, or open a different app.
 *
 * This function is now only the wiring: it creates the shared state, composes
 * the modules around it in dependency order, and hands back one flat API. The
 * state owns the mutable refs, the invoice module derives what the buyer sees,
 * eligibility decides what they can do, and the loader sequences reads. No
 * module reaches into another's private state.
 */
export function usePaymentCheckout(preferredCurrency?: () => SupportedCurrency | undefined) {
  const api = usePaymentApi()
  const { client } = useSolanaClient()
  const wallet = useSolanaWallet()
  const { publicKey } = wallet
  const { execute } = useWalletSignAndSendTransaction()
  const { execute: signTransactions } = useWalletSignTransactions()
  const budget = useBudget()

  /**
   * Plan 0030: the installed iPhone app never holds a wallet connection, so the
   * buyer there is the account's linked wallet. It pays from an allowance this
   * app holds the key for; a wallet payment opens the wallet's own browser.
   */
  const { user } = useAuth()
  const homeScreenApp = detectIosHomeScreenApp()
  const standIn = computed<Address | null>(() =>
    homeScreenApp && !publicKey.value && user.value?.wallet ? address(user.value.wallet) : null
  )
  /** Who pays: the connected wallet, or the installed app's linked one. */
  const payerKey = () => publicKey.value ?? standIn.value

  const state = useCheckoutState()
  const {
    payload, code, record, loading, error, failure, busy, signature,
    selectedCurrency, activePda, discount, discountInput, discountBusy, discountError
  } = state

  const {
    options, selected, offersChoice, priceAmount, payableAmount, payableLamports,
    priceLamports, paymentName, paymentDescription, paymentMemo, items, addressFor
  } = useCheckoutInvoice(state)

  const { costs, costsError, refreshCosts, treasuryTokenAccountMissing } = useCheckoutCosts(
    payload,
    selected,
    payableAmount
  )

  const {
    budgetState,
    tokenBudgetState,
    budgetObstacle,
    sessionReady,
    refreshBudget,
    activeBudget,
    canPaySilently
  } = useCheckoutBudget({
    payer: payerKey,
    payload,
    selected,
    payableAmount,
    budget
  })

  const {
    settled,
    standingIn,
    canPayFromAllowance,
    canPayWithWallet,
    blockedReason,
    stage
  } = useCheckoutEligibility({
    state,
    wallet,
    treasuryTokenAccountMissing,
    canPaySilently,
    activeBudget,
    sessionReady,
    standIn
  })

  const {
    checkNow,
    stopPolling,
    startPolling,
    watchAddresses,
    settleFromChain,
    restartChainReads
  } = useCheckoutChain({ payload, record, settled, activePda, options, api, client })

  /**
   * The rent-exempt minimum for a zero-data account, on the invoice's own
   * cluster. `rents.ts` holds the answer for a minute, so a second payment on
   * the same page asks the cluster nothing. An unanswerable cluster is not an
   * unsafe wallet: it answers null and the check is skipped.
   */
  async function rentExemptMinimum(): Promise<number | null> {
    try {
      return await rentMinimum(client, 0, payload.value?.cluster ?? '')
    } catch {
      return null
    }
  }

  const { holding, holdProgress, beginHold, stopHold, pay, method } = useCheckoutPayment({
    api,
    budget,
    client,
    restartChainReads,
    execute,
    signTransactions,
    payer: payerKey,
    payload,
    record,
    busy,
    signature,
    failure,
    settled,
    canPaySilently,
    canPayFromAllowance,
    selected,
    payableAmount,
    costs,
    costsError,
    refreshCosts,
    addressFor,
    rentMinimum: rentExemptMinimum,
    standingIn
  })

  // The funnel's last stage: one settle per page load, timed from the load, and
  // never twice for a payment the poll and the page both observed.
  const funnel = useFunnel()
  let openedAt = 0
  let reportedSettle = false
  watch(loading, (value) => {
    if (!value) return
    // A load is a new attempt: the clock restarts and the settle is unreported
    // again, so the next invoice on this page reports its own settle.
    openedAt = Date.now()
    reportedSettle = false
  })
  watch(settled, (isSettled) => {
    if (!isSettled || reportedSettle || !payload.value) return
    reportedSettle = true
    funnel.capture('checkout_settled', {
      currency: selected.value.currency,
      method: method.value,
      seconds_to_settle: openedAt ? Math.round((Date.now() - openedAt) / 1000) : 0
    })
  })

  const { applyDiscount, clearDiscount, recheckDiscount } = useCheckoutDiscount({
    state,
    api,
    priceAmount,
    payableAmount,
    selected,
    buyer: () => payerKey()?.toString() ?? null,
    stopHold,
    refreshCosts,
    refreshBudget,
    addressFor
  })

  // The session arrives after the page: once the linked wallet is known, its
  // allowance decides which button the installed app can offer.
  watch(standIn, () => void refreshBudget())

  const { load, selectCurrency } = useCheckoutLoader({
    state,
    api,
    wallet,
    selected,
    payableAmount,
    addressFor,
    stopHold,
    applyDiscount,
    recheckDiscount,
    refreshCosts,
    refreshBudget,
    stopPolling,
    startPolling,
    watchAddresses,
    settleFromChain,
    restartChainReads,
    preferredCurrency
  })

  return {
    payload,
    activePda,
    code,
    options,
    selected,
    selectedCurrency,
    selectCurrency,
    offersChoice,
    payableAmount,
    priceAmount,
    activeBudget,
    tokenBudgetState,
    record,
    loading,
    error,
    failure,
    busy,
    signature,
    discount,
    discountInput,
    discountBusy,
    discountError,
    budgetState,
    budgetObstacle,
    sessionReady,
    holding,
    holdProgress,
    beginHold,
    stopHold,
    method,
    payableLamports,
    priceLamports,
    costs,
    costsError,
    settled,
    paymentName,
    paymentDescription,
    paymentMemo,
    items,
    canPaySilently,
    canPayFromAllowance,
    canPayWithWallet,
    blockedReason,
    treasuryTokenAccountMissing,
    stage,
    standingIn,
    homeScreenApp,
    checkNow,
    load,
    pay,
    applyDiscount,
    clearDiscount
  }
}
