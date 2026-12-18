import type { SolanaClient } from '@vue-solana/nuxt'
import { address, type Address } from '@vue-solana/nuxt/kit'
import type { ComputedRef, Ref } from 'vue'
import { deriveBudgetPda, deriveTokenBudgetPda, type TokenBudgetState } from './budgetMath'
import { signAndSendOurselves, settlePrepared } from './budgetTransactions'
import {
  base64WireTransaction,
  buildInstruction,
  buildMemoInstruction,
  compileWireTransaction,
  computeUnitLimitInstruction,
  deriveAssociatedTokenAddress,
  deriveConfigPda,
  preparedInstructionsMatch,
  wireFromBase64
} from './usePaymentProgram'
import { ensureSessionSigner } from './useSessionKey'
import type { BudgetAllowanceView } from './useBudgetAllowances'
import type { useBudgetMessages } from './useBudgetMessages'
import type { BudgetPageState } from './useBudgetPageState'
import { useWalletSignTransactions } from './useWalletSignTransaction'

/**
 * Sets, raises or lowers the allowance on screen.
 *
 * Each currency's allowance asks for exactly one wallet approval in its life:
 * funding the pot to the limit, topping up the session key's fee float, and
 * registering (or rotating) the session key that pays silently afterwards.
 * Everything a person can change about the allowance is that same approval, and
 * a *different* limit set mid-month starts the month over, so the limit they
 * typed is the limit they can actually spend (see `applyLimit`).
 */
export function useBudgetApply(deps: {
  state: BudgetPageState
  messages: ReturnType<typeof useBudgetMessages>
  budgetApi: ReturnType<typeof useBudget>
  client: SolanaClient
  publicKey: Ref<Address | null>
  activeMint: ComputedRef<Address | null>
  tokenBudget: ComputedRef<TokenBudgetState | null>
  view: ComputedRef<BudgetAllowanceView | null>
  refresh: () => Promise<void>
  amountLabel: (amount: number) => string
  toBaseUnits: (amount: number) => number
  unitLabel: ComputedRef<string>
  /**
   * Plan 0030: approve the allowance for this key instead of this device's own.
   * The wallet's browser signs for the installed iPhone app, which holds the
   * private half; no key is created or stored here.
   */
  sessionKey?: Ref<Address | null>
}) {
  const { state, messages, budgetApi, client, publicKey } = deps
  const { activeMint, tokenBudget, view, refresh, amountLabel, toBaseUnits, unitLabel } = deps
  const { busy, failure, failureTitle, success, activeCurrency, limitAmount, budget } = state
  const { recordFailure, resetMessages } = messages
  const { t } = useI18n()
  const { execute: signTransactions } = useWalletSignTransactions()

  /** One instruction in the allowance transaction, as the IDL and Kit build it. */
  type AllowanceInstruction = ReturnType<typeof computeUnitLimitInstruction>

  /**
   * The relayer's address when it will pay this signature's network fee, or null
   * when it will not — no relayer, a paused one, or this wallet's daily opens
   * used up. A wallet that gets no sponsorship simply pays its own fee, which is
   * what every allowance did before sponsorship existed.
   */
  async function sponsorAddress(buyer: Address): Promise<Address | null> {
    try {
      const info = await usePaymentApi().getSponsor(buyer)
      const free = info.available && info.open_available !== false
      return free && info.address ? address(info.address) : null
    } catch {
      return null
    }
  }

  /**
   * Asks the relayer for this allowance, signed as fee payer, and checks that
   * what came back is exactly the allowance this page meant. Returns null when
   * the relayer declines, so the caller can pay the fee itself.
   *
   * The prepared bytes are compared against the instructions built here before
   * the wallet is asked to sign them: the deposit they move is the buyer's own
   * money, so a server that returned something else would be asking for more
   * than a fee.
   */
  async function preparedAllowance(input: {
    buyer: Address
    relayer: Address
    mint: Address | null
    instructions: AllowanceInstruction[]
    monthlyLimit: number
    sessionKey: string
    restart: boolean
    memo: string
  }): Promise<{
    wire: ReturnType<typeof wireFromBase64>
    /** The relayer's signature, which is also the transaction's id. */
    signature: string
    settle: (transaction: string) => Promise<string>
  } | null> {
    const api = usePaymentApi()
    const fields = {
      buyer: input.buyer,
      mint: input.mint ?? '',
      monthly_limit: input.monthlyLimit,
      session_key: input.sessionKey,
      restart: input.restart,
      memo: input.memo,
      cluster: useRuntimeConfig().public.cluster as string
    }
    let prepared
    try {
      prepared = await api.sponsorPrepareBudget(fields)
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
      signature: prepared.signature,
      settle: async (transaction: string) => {
        const response = await api.sponsorSettleBudget({ ...fields, transaction })
        return response.signature
      }
    }
  }

  async function saveLimit() {
    const units = Number(limitAmount.value)
    const limit = toBaseUnits(units)
    if (!Number.isFinite(limit) || limit <= 0) {
      failure.value = t('budget.errors.badLimit', { currency: unitLabel.value })
      return
    }
    resetMessages()
    await applyLimit(limit, 'save')
  }

  /**
   * Moves this currency's allowance onto this device: the same instruction the
   * first setup uses, which rewrites `session_key` — so every other device stops
   * being able to spend. The limit written is what the pot already holds, since
   * `open_*_budget` tops the pot up to the limit it is given; rotating at the old
   * limit would pull the spent part back out of the wallet.
   *
   * The key it installs is this device's own, not a fresh one. The key being
   * replaced belongs to the other device and could only be swept from there,
   * while a fresh key here would strand the float this device already holds and
   * buy a second one — reusing it puts that float back to work instead.
   */
  async function rotateToThisDevice() {
    const current = view.value
    if (!current) return
    resetMessages()
    const funded = Math.min(current.limit, current.pot)
    if (funded <= 0) {
      failureTitle.value = t('budget.errors.nothingToTakeOver')
      failure.value = t('budget.errors.emptyPot', { currency: unitLabel.value })
      return
    }
    await applyLimit(funded, 'rotate')
  }

  /**
   * Puts the pot back to the monthly limit mid-month, in one approval. What was
   * already spent this month still counts: a refill is not a way past the
   * buyer's own ceiling, only a new limit starts the month over.
   */
  async function refill() {
    const current = view.value
    if (!current) return
    resetMessages()
    await applyLimit(current.limit, 'refill')
  }

  /**
   * The one signature each currency's allowance ever asks for: funds the pot to
   * the limit, tops up the session key's fee float, and registers (or rotates)
   * the session key that will pay silently afterwards.
   */
  async function applyLimit(limit: number, intent: 'save' | 'rotate' | 'refill') {
    const buyer = publicKey.value
    if (!buyer) return

    resetMessages()

    busy.value = true
    try {
      const session = deps.sessionKey
        ? { address: deps.sessionKey.value }
        : await ensureSessionSigner(buyer)
      if (!session.address) throw new Error(t('budget.errors.noSessionKey'))
      const mint = activeMint.value
      const existing = activeCurrency.value === 'sol' ? budget.value : tokenBudget.value
      // Payvand pays this signature's network fee when its relayer is free to.
      // The deposit, the rent and the float stay the buyer's, so only the fee
      // leaves the balance check when it is sponsored.
      const sponsored = await sponsorAddress(buyer)
      const fee = (total: number, fee: number) => (sponsored ? total - fee : total)

      // 1. Would this wallet be able to fund the signature at all? A wallet that
      //    cannot cover it reports a useless "cannot simulate" warning and a bare
      //    "Internal error" after approval — so say what is missing first.
      if (!mint) {
        const cost = await budgetApi.openBudgetCost(buyer, limit, session.address)
        const balance = Number(
          (await client.rpc.getBalance(buyer, { commitment: 'confirmed' }).send()).value
        )
        if (balance < fee(cost.total, cost.fee)) {
          failureTitle.value = t('budget.errors.notEnoughSol')
          failure.value = t('budget.errors.notEnoughSolBody', {
            balance: lamportsToSol(balance),
            limit: lamportsToSol(limit),
            total: lamportsToSol(cost.total),
            topUp: lamportsToSol(cost.topUp),
            feeFloat: lamportsToSol(cost.feeFloat),
            rent: lamportsToSol(cost.rent),
            fee: lamportsToSol(cost.fee)
          })
          return
        }
      } else {
        // A token allowance also needs the tokens themselves, and a little SOL
        // for the account rent and fees the payout of the vault depends on.
        const cost = await budgetApi.openTokenBudgetCost(buyer, mint, session.address)
        const balance = Number(
          (await client.rpc.getBalance(buyer, { commitment: 'confirmed' }).send()).value
        )
        if (balance < fee(cost.total, cost.fee)) {
          failureTitle.value = t('budget.errors.notEnoughSolFees')
          failure.value = t('budget.errors.feeBody', {
            total: lamportsToSol(cost.total),
            currency: unitLabel.value
          })
          return
        }

        // Only the gap between the limit and what the vault already holds comes
        // out of the wallet; a takeover moves nothing at all.
        const held = await client.rpc
          .getTokenAccountBalance(await deriveAssociatedTokenAddress(buyer, mint), {
            commitment: 'confirmed'
          })
          .send()
          .then(balance => Number(balance.value.amount))
          .catch(() => 0)
        const needed = Math.max(0, limit - (view.value?.pot ?? 0))
        if (intent !== 'rotate' && held < needed) {
          failureTitle.value = t('budget.errors.notEnoughToken', { currency: unitLabel.value })
          failure.value = t('budget.errors.tokenBody', {
            held: amountLabel(held),
            needed: amountLabel(needed),
            limit: amountLabel(limit)
          })
          return
        }
      }

      // 2. Build it with a memo so the wallet and explorers can describe it,
      //    then simulate it before the popup: a transaction that reaches the
      //    wallet is one that will actually succeed.
      //
      //    A different limit set mid-month is a new month. The program keeps
      //    `spent` across a top-up on purpose — that is what stops a refill from
      //    being a way past your own ceiling — so setting 20 after spending 5 of
      //    10 would leave 15 spendable, not 20. Retiring the allowance and
      //    opening it again in this same transaction is the one start-over the
      //    deployed program allows: one approval, the same session key, and the
      //    counter back at zero. Only a saved limit that differs from the
      //    current one does this: a refill at the same limit keeps the spent
      //    part counting, and a rotation moves the same allowance to this
      //    device, so both stay a plain top-up.
      const current = view.value
      const spentThisMonth
        = current && !current.rolledOver ? Math.max(0, current.limit - current.remaining) : 0
      const restarts = intent === 'save'
        && Boolean(existing)
        && current !== null
        && limit !== current.limit
        && spentThisMonth > 0

      const budgetAddress = mint
        ? await deriveTokenBudgetPda(buyer, mint)
        : await deriveBudgetPda(buyer)
      const reopen = mint
        ? buildInstruction(
            'open_token_budget',
            { monthly_limit: limit },
            {
              buyer,
              budget: budgetAddress,
              mint,
              buyer_token_account: await deriveAssociatedTokenAddress(buyer, mint),
              vault: await deriveAssociatedTokenAddress(budgetAddress, mint),
              session_key: session.address,
              config: await deriveConfigPda()
            }
          )
        : buildInstruction(
            'open_budget',
            { monthly_limit: limit },
            {
              buyer,
              budget: budgetAddress,
              session_key: session.address,
              config: await deriveConfigPda()
            }
          )
      // Retiring first returns the pot (and the rent) before the reopen asks for
      // the new limit, so the wallet is only ever asked for the difference.
      const retire = !restarts
        ? null
        : mint
          ? buildInstruction(
              'close_token_budget',
              {},
              {
                buyer,
                budget: budgetAddress,
                mint,
                buyer_token_account: await deriveAssociatedTokenAddress(buyer, mint),
                vault: await deriveAssociatedTokenAddress(budgetAddress, mint)
              }
            )
          : buildInstruction('close_budget', {}, { budget: budgetAddress, buyer })

      const freshMonth = restarts ? ' for a new month' : ''
      let memoText = `Payvand: keep ${amountLabel(limit)} as your monthly budget `
        + '(still your funds, withdrawable anytime)'
      if (intent === 'rotate') {
        memoText = 'Payvand: pay from this device, same limit, other devices revoked'
      } else if (intent === 'refill') {
        memoText = `Payvand: refill your own ${unitLabel.value} budget to ${amountLabel(limit)} `
          + '(still your funds)'
      } else if (existing) {
        memoText = `Payvand: top up your own ${unitLabel.value} budget to ${amountLabel(limit)}`
          + `${freshMonth} (still your funds)`
      }
      const memo = buildMemoInstruction(memoText, buyer)
      // The compute-unit limit comes first on both paths. Without one a wallet
      // adds its own priority price (Solflare's is 20,000 lamports); on the
      // sponsored path that price would be a fee Payvand pays and nothing
      // refunds, and on the wallet path it is a charge nobody asked for.
      const payload: AllowanceInstruction[] = []
      if (retire) payload.push(retire)
      payload.push(reopen, memo)
      const instructions = [computeUnitLimitInstruction(), ...payload]

      const prepared = sponsored
        ? await preparedAllowance({
            buyer,
            relayer: sponsored,
            mint,
            instructions: payload,
            monthlyLimit: limit,
            sessionKey: session.address,
            restart: Boolean(retire),
            memo: memoText
          })
        : null
      if (prepared) {
        const [signed] = await signTransactions([prepared.wire])
        // The API only submits the allowance and returns its signature. Wait
        // for it to confirm before refreshing, or the read sees the old state.
        await settlePrepared(client, prepared.signature, () =>
          prepared.settle(base64WireTransaction(signed!))
        )
      } else {
        const wire = await compileWireTransaction({
          instruction: instructions,
          payer: buyer,
          rpc: client.rpc
        })
        await budgetApi.preflight(wire)

        await signAndSendOurselves(client, signTransactions, wire)
      }
      if (intent === 'rotate') {
        success.value = t('budget.success.rotated', { limit: amountLabel(limit) })
      } else if (intent === 'refill') {
        success.value = t('budget.success.refilled', { limit: amountLabel(limit) })
      } else if (existing) {
        success.value = restarts
          ? t('budget.success.restarted', { limit: amountLabel(limit) })
          : t('budget.success.updated')
      } else {
        success.value = t('budget.success.enabled', { currency: unitLabel.value })
      }
      await refresh()
    } catch (error) {
      recordFailure(error)
    } finally {
      busy.value = false
    }
  }

  return { saveLimit, rotateToThisDevice, refill }
}
