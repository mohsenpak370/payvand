import { address, type Address } from '@vue-solana/nuxt/kit'
import type { ComputedRef, Ref } from 'vue'
import { budgetBaseUnits } from '~/utils/budgetAmount'
import type { BudgetAllowanceView } from './useBudgetAllowances'
import type { BudgetPageState } from './useBudgetPageState'

/**
 * Why the network fee of this signature is the wallet's to pay, when Payvand
 * does not cover it. `null` means it is covered.
 */
export type OpenFeeReason = 'noRelayer' | 'paused' | 'openCap' | 'other' | null

/** What one signature costs in SOL, row by row, for the quote card. */
export interface BudgetOpenCost {
  /** `covered` marks a row someone else pays (the network fee, when Payvand does). */
  rows: { key: string, lamports: number, covered?: boolean }[]
  total: number
}

/**
 * Prices the limit on screen: what its next signature would move out of the
 * wallet, read from the same accounts the program reads.
 *
 * Every keystroke in the limit field would be a handful of RPC reads, so the
 * quote waits for the typing to pause. A refill, a save or a close also moves
 * it, because the top-up is `limit - pot` — the quote follows the allowance
 * state, not only the field.
 */
export function useBudgetQuote(deps: {
  state: BudgetPageState
  budgetApi: ReturnType<typeof useBudget>
  publicKey: Ref<Address | null>
  activeMint: ComputedRef<Address | null>
  view: ComputedRef<BudgetAllowanceView | null>
}) {
  const { state, budgetApi, publicKey, activeMint, view } = deps
  const { activeCurrency, limitAmount, deviceKeyAddress } = state

  /**
   * The SOL cost of the signature that would apply this limit, row by row. The
   * session-key float comes from `session_fee_float` on chain for both
   * currencies, so a policy change moves this too.
   */
  const openCost = ref<BudgetOpenCost | null>(null)
  const openCostLoading = ref(false)
  /** Why the fee row is the wallet's, so the card can say it in words. */
  const openFeeReason = ref<OpenFeeReason>(null)

  /** The limit being priced, in base units; 0 while the field holds no amount. */
  const limitBaseUnits = computed(() => {
    const units = budgetBaseUnits(activeCurrency.value, Number(limitAmount.value))
    return Number.isFinite(units) && units > 0 ? units : 0
  })

  /** A real limit the chain could not price — as opposed to one still on its way. */
  const openCostMissing = computed(
    () => limitBaseUnits.value > 0 && !openCostLoading.value && !openCost.value
  )

  /**
   * Whether Payvand's relayer pays this signature's network fee. The fee row
   * says so and the total leaves it out, because that is what the wallet will
   * actually be asked for; a quote that cannot ask prices the fee as its own.
   * `open_available` is the open cap: a wallet whose free opens are used up
   * pays its own fee, so the quote must say so before the wallet signs.
   */
  async function feeReasonFor(buyer: Address): Promise<OpenFeeReason> {
    try {
      const info = await usePaymentApi().getSponsor(buyer)
      if (info.paused) return 'paused'
      if (!info.address) return 'noRelayer'
      if (info.open_available === false) return 'openCap'
      // Another deployment-wide limit, or a caller limit the page cannot name:
      // the fee is still the wallet's, and the card says so without guessing.
      if (!info.available) return 'other'
      return null
    } catch {
      return 'other'
    }
  }

  async function refreshOpenCost() {
    const buyer = publicKey.value
    const limit = limitBaseUnits.value
    if (!buyer || limit <= 0) {
      openCost.value = null
      openFeeReason.value = null
      openCostLoading.value = false
      return
    }
    openCostLoading.value = true
    try {
      const sessionAddress = deviceKeyAddress.value ? address(deviceKeyAddress.value) : undefined
      const mint = activeMint.value
      const reason = await feeReasonFor(buyer)
      openFeeReason.value = reason
      const sponsored = reason === null
      const feeRow = sponsored
        ? { key: 'fee', lamports: 0, covered: true }
        : undefined
      if (mint) {
        const cost = await budgetApi.openTokenBudgetCost(buyer, mint, sessionAddress)
        openCost.value = {
          rows: [
            { key: 'feeFloat', lamports: cost.feeFloat },
            { key: 'rent', lamports: cost.rent },
            feeRow ?? { key: 'fee', lamports: cost.fee }
          ],
          total: sponsored ? cost.total - cost.fee : cost.total
        }
      } else {
        const cost = await budgetApi.openBudgetCost(buyer, limit, sessionAddress)
        openCost.value = {
          rows: [
            { key: 'topUp', lamports: cost.topUp },
            { key: 'feeFloat', lamports: cost.feeFloat },
            { key: 'rent', lamports: cost.rent },
            feeRow ?? { key: 'fee', lamports: cost.fee }
          ],
          total: sponsored ? cost.total - cost.fee : cost.total
        }
      }
    } catch {
      // A quote that needs the chain and cannot reach it says so, rather than
      // promising a number.
      openCost.value = null
    } finally {
      openCostLoading.value = false
    }
  }

  let costTimer: ReturnType<typeof setTimeout> | undefined

  function scheduleOpenCost() {
    clearTimeout(costTimer)
    costTimer = setTimeout(() => {
      void refreshOpenCost()
    }, 300)
  }

  watch([publicKey, activeMint], () => {
    void refreshOpenCost()
  })
  // Set by `refresh()` once it knows which key this device holds.
  watch(deviceKeyAddress, () => {
    void refreshOpenCost()
  })
  watch(view, () => {
    void refreshOpenCost()
  })
  watch(limitAmount, scheduleOpenCost)
  onBeforeUnmount(() => {
    clearTimeout(costTimer)
  })

  return { openCost, openCostMissing, openFeeReason }
}
