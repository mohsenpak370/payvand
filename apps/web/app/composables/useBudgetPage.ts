import type { Address } from '@vue-solana/nuxt/kit'
import type { Ref } from 'vue'
import { useBudgetAllowances } from './useBudgetAllowances'
import { useBudgetApply } from './useBudgetApply'
import { useBudgetLimit } from './useBudgetLimit'
import { useBudgetMessages } from './useBudgetMessages'
import { useBudgetPageState } from './useBudgetPageState'
import { useBudgetReclaim } from './useBudgetReclaim'

/**
 * The monthly allowance page, wired once.
 *
 * This function is only the wiring: it creates the shared state, composes the
 * modules around it in dependency order, and hands back one flat API. The
 * state owns the refs, the allowances module reads the chain and derives what
 * the card shows, and the apply and reclaim modules are the two directions
 * money can move. The page itself only
 * decides which of those actions to offer.
 */
export function useBudgetPage(options: {
  /** Plan 0030: sign for the installed app's key, as the approve page does. */
  sessionKey?: Ref<Address | null>
  /**
   * Plan 0030: read the allowance of this wallet instead of a connected one.
   * The installed iPhone app holds no wallet connection; it reads the account's
   * linked wallet and hands every signature to the wallet's own browser.
   */
  buyer?: Ref<Address | null>
} = {}) {
  const wallet = useSolanaWallet()
  const publicKey = options.buyer ?? wallet.publicKey
  const connected = options.buyer
    ? computed(() => Boolean(options.buyer!.value))
    : wallet.connected
  const { client } = useSolanaClient()
  const budgetApi = useBudget()

  const state = useBudgetPageState()
  const {
    currencies, activeCurrency, limitAmount, busy, failure, failureTitle, success,
    deviceKeyAddress, recoverableFloat, sweeping, budgetsRead
  } = state

  const {
    activeMint, tokenBudget, view, foreignDevice, liveSessionKeys, openCurrencies,
    refillNeeded, refresh, refreshRecoverableFloat
  } = useBudgetAllowances({ state, budgetApi, publicKey, sessionKey: options.sessionKey })

  const { unitLabel, amountLabel, toBaseUnits, defaultLimits } = useBudgetLimit(state)

  const messages = useBudgetMessages(state)

  const { saveLimit, rotateToThisDevice, refill } = useBudgetApply({
    state,
    messages,
    budgetApi,
    client,
    publicKey,
    activeMint,
    tokenBudget,
    view,
    refresh,
    amountLabel,
    toBaseUnits,
    unitLabel,
    sessionKey: options.sessionKey
  })

  const { closeBudget, closeAll, recoverFloat } = useBudgetReclaim({
    state,
    messages,
    budgetApi,
    client,
    publicKey,
    view,
    openCurrencies,
    liveSessionKeys,
    refresh,
    refreshRecoverableFloat,
    unitLabel
  })

  return {
    connected,
    currencies,
    activeCurrency,
    limitAmount,
    defaultLimits,
    busy,
    failure,
    failureTitle,
    success,
    view,
    foreignDevice,
    deviceKeyAddress,
    recoverableFloat,
    sweeping,
    refillNeeded,
    budgetsRead,
    openCurrencies,
    saveLimit,
    rotateToThisDevice,
    refill,
    closeBudget,
    closeAll,
    recoverFloat,
    refresh
  }
}
