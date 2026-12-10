import type { Address } from '@vue-solana/nuxt/kit'
import {
  remainingThisMonth as remainingThisMonthFn,
  tokenRemainingThisMonth as tokenRemainingThisMonthFn,
  type BudgetState,
  type TokenBudgetState
} from './budgetMath'
import {
  loadBudgetAccount,
  loadTokenBudgetAccount,
  tokenVault
} from './budgetAccounts'
import {
  preflightBudgetTransaction,
  sweepSessionFloat as sweepSessionFloatTx,
  sweepableSessionFloat
} from './budgetTransactions'
import { createSolBudgetOps } from './budgetSolOps'
import { createTokenBudgetOps } from './budgetTokenOps'
import { rentMinimum as sharedRentMinimum } from './rents'

// Import the pure helpers and types from budgetMath.ts and budgetAccounts.ts,
// not from here: Nuxt auto-imports every composables export, so re-exporting
// them would register each name twice ("Duplicated imports").

/** Reads and interprets a buyer's budget straight from the cluster. */
export function useBudget() {
  const { client } = useSolanaClient()
  // Both open instructions top the session key up to
  // `Config::session_fee_float`, so the quotes read the same account the
  // program does.
  const feeConfig = useFeeConfig()

  const rentMinimum = (space: number) => sharedRentMinimum(client, space)

  const loadBudget = (buyer: Address, options: { force?: boolean } = {}) =>
    loadBudgetAccount(client, buyer, options)
  const loadTokenBudget = (buyer: Address, mint: Address, options: { force?: boolean } = {}) =>
    loadTokenBudgetAccount(client, buyer, mint, options)

  const sol = createSolBudgetOps({ client, feeConfig, rentMinimum, loadBudget })
  const token = createTokenBudgetOps({ client, feeConfig, rentMinimum, loadTokenBudget })

  return {
    loadBudget,
    remainingThisMonth: (budget: BudgetState) => remainingThisMonthFn(budget),
    ...sol,
    preflight: (wire: Parameters<typeof preflightBudgetTransaction>[1]) =>
      preflightBudgetTransaction(client, wire),
    sweepableFloat: (sessionAddress: Address) => sweepableSessionFloat(client, sessionAddress),
    sweepSessionFloat: (buyer: Address) => sweepSessionFloatTx(client, buyer),
    tokenVault,
    loadTokenBudget,
    tokenRemainingThisMonth: (budget: TokenBudgetState) => tokenRemainingThisMonthFn(budget),
    ...token
  }
}
