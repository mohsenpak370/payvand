import type { SolanaClient } from '@vue-solana/nuxt'
import { address, type Address } from '@vue-solana/nuxt/kit'
import type { ComputedRef, Ref } from 'vue'
import { deriveBudgetPda, deriveTokenBudgetPda } from './budgetMath'
import {
  base64WireTransaction,
  buildInstruction,
  buildMemoInstruction,
  compileWireTransaction,
  deriveAssociatedTokenAddress,
  mintForCurrency,
  preparedInstructionsMatch,
  wireFromBase64
} from './usePaymentProgram'
import { confirmSignature } from './budgetTransactions'
import { forgetSessionSigner } from './useSessionKey'
import { currencySymbol, type SupportedCurrency } from './usePaymentApi'
import type { BudgetAllowanceView } from './useBudgetAllowances'
import type { useBudgetMessages } from './useBudgetMessages'
import type { BudgetPageState } from './useBudgetPageState'

/**
 * Takes money back out: closing one currency's allowance, and sweeping the
 * session key's float home when it stopped paying for anything.
 *
 * The session key is only forgotten once no allowance is left to spend with it,
 * and only after its float is back. Every path that drops a key goes through
 * `sweepHomeAndForget`, so none can strand lamports on a key it forgets.
 */
export function useBudgetReclaim(deps: {
  state: BudgetPageState
  messages: ReturnType<typeof useBudgetMessages>
  budgetApi: ReturnType<typeof useBudget>
  client: SolanaClient
  execute: ReturnType<typeof useSolanaSignAndSendTransaction>['execute']
  publicKey: Ref<Address | null>
  view: ComputedRef<BudgetAllowanceView | null>
  openCurrencies: ComputedRef<SupportedCurrency[]>
  liveSessionKeys: ComputedRef<Address[]>
  refresh: () => Promise<void>
  refreshRecoverableFloat: () => Promise<void>
  unitLabel: ComputedRef<string>
}) {
  const { state, messages, budgetApi, client, execute, publicKey } = deps
  const { view, openCurrencies, liveSessionKeys, refresh, refreshRecoverableFloat } = deps
  const { unitLabel } = deps
  const {
    busy, failure, failureTitle, success, budget, tokenBudgets,
    deviceKeyAddress, recoverableFloat, sweeping, budgetsRead
  } = state
  const { recordFailure, describeFailure, resetMessages } = messages
  const { t } = useI18n()
  const { execute: signTransactions } = useSolanaSignTransactions()

  /**
   * The relayer's address when it will pay this close's network fee, or null
   * when it will not — no relayer, a paused one, or this wallet's daily closes
   * used up. A wallet that gets no sponsorship pays its own fee, as every close
   * did before sponsorship existed.
   */
  async function closeRelayer(buyer: Address): Promise<Address | null> {
    try {
      const info = await usePaymentApi().getSponsor(buyer)
      const free = info.available && info.close_available !== false
      return free && info.address ? address(info.address) : null
    } catch {
      return null
    }
  }

  /**
   * Asks the relayer for this close, signed as fee payer, and checks that what
   * came back is exactly the close this page meant. Returns null when the
   * relayer declines, so the caller can pay the fee itself.
   */
  async function preparedClose(input: {
    buyer: Address
    relayer: Address
    mint: Address | null
    instructions: ReturnType<typeof buildInstruction>[]
    memo: string
  }): Promise<{
    wire: ReturnType<typeof wireFromBase64>
    settle: (transaction: string) => Promise<string>
  } | null> {
    const api = usePaymentApi()
    const fields = {
      buyer: input.buyer,
      mint: input.mint ?? '',
      memo: input.memo,
      cluster: useRuntimeConfig().public.cluster as string
    }
    let prepared
    try {
      prepared = await api.sponsorPrepareBudgetClose(fields)
    } catch {
      // Declined, capped or unreachable: the wallet pays the fee instead.
      return null
    }
    const wire = wireFromBase64(prepared.transaction)
    if (!preparedInstructionsMatch(wire, input.relayer, input.instructions)) {
      throw new Error(t('budget.errors.preparedMismatch'))
    }
    return {
      wire,
      settle: async (transaction: string) => {
        const response = await api.sponsorSettleBudgetClose({ ...fields, transaction })
        return response.signature
      }
    }
  }

  /**
   * Sweeps this device's float home and only then forgets the key — the one
   * place a session key is dropped, so no path can forget one still holding
   * lamports. Throws with the key and its float intact, which is what leaves a
   * retry.
   */
  async function sweepHomeAndForget(buyer: Address): Promise<number> {
    const { swept } = await budgetApi.sweepSessionFloat(buyer)
    forgetSessionSigner(buyer)
    deviceKeyAddress.value = null
    recoverableFloat.value = 0
    return swept
  }

  /**
   * Sends a stranded float home after the key stopped paying for anything: a
   * rotated-out device, or a budget closed from another one.
   */
  async function recoverFloat() {
    const buyer = publicKey.value
    const key = deviceKeyAddress.value
    if (!buyer || !key || !budgetsRead.value || liveSessionKeys.value.includes(key)) return
    resetMessages()
    sweeping.value = true
    try {
      const swept = await sweepHomeAndForget(buyer)
      success.value = t('budget.success.floatRecovered', { amount: lamportsToSol(swept) })
    } catch (error) {
      recordFailure(error)
    } finally {
      sweeping.value = false
    }
  }

  /**
   * Hands the float back after the last allowance is gone, and says what
   * happened to it: the close worked either way, so the message must not claim
   * everything came back when the float is still out there.
   *
   * A key this device does not hold cannot be swept from here, and it cannot be
   * recovered from here later either — only the device that holds it can sign
   * its transfer. So that case reads the balance and names the float instead of
   * reporting a plain success, which is the difference between "your money is
   * back" and "0.03 SOL is on a key you do not have".
   */
  async function handBackFloat(buyer: Address, sessionKey: Address, heldHere: boolean) {
    if (!heldHere) {
      const stranded = await budgetApi.sweepableFloat(sessionKey).catch(() => 0)
      success.value = stranded > 0
        ? t('budget.success.closedFloatElsewhere', {
            currency: unitLabel.value,
            amount: lamportsToSol(stranded)
          })
        : t('budget.success.closed', { currency: unitLabel.value })
      return
    }
    try {
      await sweepHomeAndForget(buyer)
      success.value = t('budget.success.closed', { currency: unitLabel.value })
    } catch (error) {
      failureTitle.value = t('budget.errors.floatNotRecovered')
      await refreshRecoverableFloat()
      failure.value = t('budget.errors.floatUnsweptBody', {
        reason: describeFailure(error),
        amount: lamportsToSol(recoverableFloat.value)
      })
    }
  }

  /** `SOL, USDC` — the currencies a message names, in the order they closed. */
  function symbolList(list: SupportedCurrency[]): string {
    return list.map(currencySymbol).join(', ')
  }

  /** The session key one currency's allowance names, if it has one. */
  function sessionKeyOf(currency: SupportedCurrency): Address | null {
    return currency === 'sol'
      ? budget.value?.sessionKey ?? null
      : tokenBudgets.value[currency]?.sessionKey ?? null
  }

  /**
   * Closes one currency's allowance: its pot and account rent come back in one
   * signature. Throws when the close did not land, so a caller that closes
   * several can name the ones that worked.
   */
  async function closeOne(buyer: Address, currency: SupportedCurrency) {
    const mint = currency === 'sol' ? null : mintForCurrency(currency, state.cluster)
    if (currency !== 'sol' && !mint) throw new Error(t('budget.errors.readFailure'))
    const instruction = mint
      ? buildInstruction(
          'close_token_budget',
          {},
          {
            buyer,
            budget: await deriveTokenBudgetPda(buyer, mint),
            mint,
            vault: await deriveAssociatedTokenAddress(
              await deriveTokenBudgetPda(buyer, mint),
              mint
            ),
            buyer_token_account: await deriveAssociatedTokenAddress(buyer, mint)
          }
        )
      : buildInstruction('close_budget', {}, { budget: await deriveBudgetPda(buyer), buyer })
    const memoText = `Payvand: close ${currencySymbol(currency)} budget and reclaim all funds`
    const memo = buildMemoInstruction(memoText, buyer)
    // Payvand pays this signature's network fee when its relayer is free to:
    // the pot and the rent are coming back to the buyer, so the fee is the
    // only cost of closing. When it will not, the wallet pays it itself.
    const relayer = await closeRelayer(buyer)
    const prepared = relayer
      ? await preparedClose({
          buyer,
          relayer,
          mint,
          instructions: [instruction, memo],
          memo: memoText
        })
      : null
    if (prepared) {
      const [signed] = await signTransactions([prepared.wire])
      const signature = await prepared.settle(base64WireTransaction(signed!))
      // The API only submits the close and returns its signature. Wait for it
      // to confirm before the next currency is closed or the page refreshes;
      // otherwise the forced read after a batch sees the earlier closes but not
      // the later ones, and the page still shows them open.
      await confirmSignature(client, signature)
    } else {
      const wire = await compileWireTransaction({
        instruction: [instruction, memo],
        payer: buyer,
        rpc: client.rpc
      })
      await budgetApi.preflight(wire)
      await execute(wire, {
        confirm: true,
        confirmation: { commitment: 'confirmed', timeoutMs: 120_000 }
      })
    }
  }

  /**
   * Reclaim one currency's pot and its account rent (1 signature). The session
   * key's float follows only when this was the last allowance — the other
   * currencies' budgets still pay with it.
   */
  async function closeBudget() {
    const buyer = publicKey.value
    if (!buyer) return

    resetMessages()
    if (!view.value) {
      failure.value = t('budget.errors.noBudgetToClose')
      return
    }
    const currency = state.activeCurrency.value
    // Captured before the account is gone: whose key it named, and whether this
    // device is the one that can sign the float's transfer home.
    const sessionKey = view.value.sessionKey
    const heldHere = deviceKeyAddress.value === sessionKey
    busy.value = true
    try {
      await closeOne(buyer, currency)
      await refresh()

      // The session key is only forgotten once no allowance is left to spend
      // with it — the other currencies' budgets still need it — and only after
      // its float is back, which `handBackFloat` does and reports. An unreadable
      // budget list answers neither question, so the key and its float stay put.
      if (!budgetsRead.value) {
        failure.value = t('budget.errors.readFailure')
        return
      }
      const anyLeft
        = Boolean(budget.value) || Object.values(tokenBudgets.value).some(entry => Boolean(entry))
      if (anyLeft) {
        success.value = t('budget.success.closed', { currency: unitLabel.value })
      } else {
        await handBackFloat(buyer, sessionKey, heldHere)
      }
    } catch (error) {
      recordFailure(error)
    } finally {
      busy.value = false
    }
  }

  /**
   * Closes every open allowance, one after another, behind a single confirm.
   * A close that fails does not stop the rest: each is signed, so they fail one
   * at a time, and the result names the ones that worked. The float comes home
   * only after the last one is gone, as in a single close.
   */
  async function closeAll() {
    const buyer = publicKey.value
    if (!buyer) return

    resetMessages()
    const targets = [...openCurrencies.value]
    if (targets.length < 2) {
      failure.value = t('budget.errors.noBudgetToClose')
      return
    }
    // Read before the accounts go: the key the last close names, and whether
    // this device holds it, are what decide the float's way home.
    const sessionKey = targets.map(sessionKeyOf).find((key): key is Address => Boolean(key)) ?? null
    const heldHere = Boolean(sessionKey) && deviceKeyAddress.value === sessionKey
    busy.value = true
    try {
      const closed: SupportedCurrency[] = []
      const failed: SupportedCurrency[] = []
      let reason = ''
      for (const currency of targets) {
        try {
          await closeOne(buyer, currency)
          closed.push(currency)
        } catch (error) {
          failed.push(currency)
          if (!reason) reason = describeFailure(error)
        }
      }
      await refresh()

      if (!budgetsRead.value) {
        failure.value = t('budget.errors.readFailure')
        return
      }
      if (failed.length > 0) {
        failureTitle.value = t('budget.errors.closeAllTitle')
        failure.value = closed.length > 0
          ? t('budget.errors.closeAllPartial', {
              closed: symbolList(closed),
              failed: symbolList(failed),
              reason
            })
          : t('budget.errors.closeAllNone', { reason })
        return
      }
      const anyLeft
        = Boolean(budget.value) || Object.values(tokenBudgets.value).some(entry => Boolean(entry))
      if (anyLeft || !sessionKey) {
        success.value = t('budget.success.closedAll', {
          count: closed.length,
          currencies: symbolList(closed)
        })
        return
      }
      if (!heldHere) {
        const stranded = await budgetApi.sweepableFloat(sessionKey).catch(() => 0)
        success.value = stranded > 0
          ? t('budget.success.closedAllFloatElsewhere', {
              currencies: symbolList(closed),
              amount: lamportsToSol(stranded)
            })
          : t('budget.success.closedAll', {
              count: closed.length,
              currencies: symbolList(closed)
            })
        return
      }
      try {
        await sweepHomeAndForget(buyer)
        success.value = t('budget.success.closedAll', {
          count: closed.length,
          currencies: symbolList(closed)
        })
      } catch (error) {
        failureTitle.value = t('budget.errors.floatNotRecovered')
        await refreshRecoverableFloat()
        failure.value = t('budget.errors.floatUnsweptBody', {
          reason: describeFailure(error),
          amount: lamportsToSol(recoverableFloat.value)
        })
      }
    } finally {
      busy.value = false
    }
  }

  return { closeBudget, closeAll, recoverFloat }
}
