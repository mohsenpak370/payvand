import type { Address } from '@vue-solana/nuxt/kit'
import type { ComputedRef, Ref } from 'vue'
import type { AllowanceIntent } from './useAllowanceTicket'
import type { BudgetAllowanceView } from './useBudgetAllowances'
import type { SupportedCurrency } from './usePaymentApi'
import { ensureSessionSigner } from './useSessionKey'

/**
 * Plan 0030: the allowance in the installed iPhone app, where no wallet answer
 * can come back.
 *
 * The app keeps its session key as always, and asks the API for a ticket naming
 * the key's public half. The wallet's own browser opens `/approve` with it and
 * signs the usual allowance transaction for that key. Nothing returns here: when
 * the app is in front again it reads the chain, and the allowance is ready once
 * it is signed by this app's key.
 */
export function useBudgetHandoff(deps: {
  buyer: Ref<Address | null>
  activeCurrency: Ref<SupportedCurrency>
  limitAmount: Ref<string>
  view: ComputedRef<BudgetAllowanceView | null>
  foreignDevice: ComputedRef<boolean>
  refresh: () => Promise<void>
  failure: Ref<string>
  failureTitle: Ref<string>
  success: Ref<string>
}) {
  const { t } = useI18n()
  const { issue } = useAllowanceTicket()

  /** Sent to the wallet and not seen on chain yet. */
  const pending = ref<AllowanceIntent | null>(null)
  /** The key the pending request names, shown so the wallet's page can be matched. */
  const pendingKey = ref<string | null>(null)
  /** Waiting for the person to say which wallet app they use. */
  const choosing = ref<AllowanceIntent | null>(null)
  const opening = ref(false)
  /** The save's limit in base units, so the return can tell it landed. */
  let expectedLimit = 0

  async function handOff(intent: AllowanceIntent, walletName?: string) {
    const buyer = deps.buyer.value
    if (!buyer || opening.value) return
    deps.failure.value = ''
    deps.failureTitle.value = ''
    deps.success.value = ''

    // The wallet the person linked with, or the one they just named. With
    // neither, ask: an iPhone browser cannot see which wallet apps exist.
    const name = walletName ?? readLastWallet()
    if (!name || !walletBrowserLink({ name }, window.location.href, window.location.origin)) {
      choosing.value = intent
      return
    }
    choosing.value = null

    const typed = Number(deps.limitAmount.value)
    if (intent === 'save' && (!Number.isFinite(typed) || typed <= 0)) {
      deps.failure.value = t('budget.errors.badLimit', { currency: deps.activeCurrency.value.toUpperCase() })
      return
    }

    opening.value = true
    try {
      const key = await ensureSessionSigner(buyer)
      const { ticket } = await issue({
        session_key: key.address,
        currency: deps.activeCurrency.value,
        // Refill and "move here" take their amounts from the chain when the
        // wallet signs, so the limit only matters to a save.
        limit: intent === 'save' ? typed : 1,
        intent
      })
      const page = `${window.location.origin}/approve?ticket=${encodeURIComponent(ticket)}`
      const link = walletBrowserLink({ name }, page, window.location.origin)
      if (!link) return
      writeLastWallet(name)
      expectedLimit = intent === 'save' ? budgetBaseUnits(deps.activeCurrency.value, typed) : 0
      pending.value = intent
      pendingKey.value = key.address
      window.location.assign(link)
    } catch (error) {
      deps.failureTitle.value = t('budget.handoff.failureTitle')
      deps.failure.value = apiErrorMessage(error, t('budget.handoff.failure'))
    } finally {
      opening.value = false
    }
  }

  /**
   * Whether the chain shows the approval: this app's key holds the allowance,
   * and a save's limit or a refill's full pot is there. Without the second
   * half, raising an allowance this app already held would look done at once.
   */
  function landed(intent: AllowanceIntent): boolean {
    const view = deps.view.value
    if (!view || deps.foreignDevice.value) return false
    if (intent === 'save') return view.limit === expectedLimit
    if (intent === 'refill') return view.pot >= view.limit
    return true
  }

  /** Back in front: read the chain, and say so once the approval is there. */
  async function checkOnReturn() {
    const intent = pending.value
    if (!intent || document.visibilityState !== 'visible') return
    await deps.refresh()
    if (landed(intent)) {
      pending.value = null
      pendingKey.value = null
      deps.success.value = t('budget.handoff.ready')
    }
  }

  onMounted(() => document.addEventListener('visibilitychange', checkOnReturn))
  onUnmounted(() => document.removeEventListener('visibilitychange', checkOnReturn))

  return { handOff, pending, pendingKey, choosing, opening, checkOnReturn }
}
