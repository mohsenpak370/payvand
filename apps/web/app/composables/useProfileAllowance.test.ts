import { computed, nextTick, ref, watch } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi, type Mock } from 'vitest'
import { ALLOWANCE_RETRY_DELAY_MS, useProfileAllowance } from './useProfileAllowance'

const WALLET = '9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin'
const OTHER = 'So11111111111111111111111111111111111111112'
const RPC_ERROR = new Error('Solana error #8100002; Decode this error by running …')

let loadBudget: Mock<(address: string) => Promise<unknown>>
let linkedWallet: ReturnType<typeof ref<string | null>>

function mount() {
  return useProfileAllowance({
    linkedWallet: linkedWallet as never,
    publicKey: ref(null) as never
  })
}

beforeEach(() => {
  vi.useFakeTimers()
  linkedWallet = ref<string | null>(WALLET)
  loadBudget = vi.fn(async () => null)
  vi.stubGlobal('ref', ref)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('watch', watch)
  vi.stubGlobal('useI18n', () => ({ t: (key: string) => key }))
  vi.stubGlobal('useBudget', () => ({
    loadBudget,
    availablePot: vi.fn(async () => 0),
    loadTokenBudget: vi.fn(async () => null)
  }))
  vi.stubGlobal('useRuntimeConfig', () => ({ public: { cluster: 'devnet' } }))
  vi.stubGlobal('currenciesForCluster', () => ['sol'])
  vi.stubGlobal('useCurrencyPreference', () => ({ currency: ref('usd') }))
  vi.stubGlobal('useSolRates', () => ref(null))
  vi.stubGlobal('mintForCurrency', () => null)
  vi.stubGlobal('currentMonthIndex', () => 0)
  vi.stubGlobal('fiatValueOf', () => 0)
  vi.stubGlobal('currencySymbol', (currency: string) => currency.toUpperCase())
})

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

describe('useProfileAllowance', () => {
  it('retries a failed read once, quietly, after a moment', async () => {
    loadBudget.mockRejectedValueOnce(RPC_ERROR)
    const { budgetError, budgetLoading, allowanceChecked } = mount()

    await vi.advanceTimersByTimeAsync(0)
    expect(loadBudget).toHaveBeenCalledTimes(1)
    // Still reading: the first failure never reaches the card.
    expect(budgetLoading.value).toBe(true)
    expect(budgetError.value).toBe('')

    await vi.advanceTimersByTimeAsync(ALLOWANCE_RETRY_DELAY_MS)
    expect(loadBudget).toHaveBeenCalledTimes(2)
    expect(budgetError.value).toBe('')
    expect(budgetLoading.value).toBe(false)
    expect(allowanceChecked.value).toBe(true)
  })

  it('shows a readable error after the retry fails too, and reads again on request', async () => {
    loadBudget.mockRejectedValueOnce(RPC_ERROR).mockRejectedValueOnce(RPC_ERROR)
    const { budgetError, budgetLoading, allowanceChecked, refreshBudget } = mount()

    await vi.advanceTimersByTimeAsync(ALLOWANCE_RETRY_DELAY_MS)
    expect(loadBudget).toHaveBeenCalledTimes(2)
    expect(budgetError.value).toBe('profile.allowanceError')
    expect(budgetLoading.value).toBe(false)
    expect(allowanceChecked.value).toBe(false)

    // The card's "Try again".
    await refreshBudget()
    expect(loadBudget).toHaveBeenCalledTimes(3)
    expect(budgetError.value).toBe('')
    expect(allowanceChecked.value).toBe(true)
  })

  it('drops a retry for a wallet that is no longer the one shown', async () => {
    loadBudget.mockRejectedValueOnce(RPC_ERROR)
    const { budgetError, allowanceAddress } = mount()
    await vi.advanceTimersByTimeAsync(0)

    linkedWallet.value = OTHER
    await nextTick()
    await vi.advanceTimersByTimeAsync(ALLOWANCE_RETRY_DELAY_MS)

    expect(allowanceAddress.value).toBe(OTHER)
    expect(loadBudget.mock.calls.map(([address]) => address)).toEqual([WALLET, OTHER])
    expect(budgetError.value).toBe('')
  })
})
