import type { Ref } from 'vue'
import type { AppliedDiscount, CartLine, ShopQuote } from '~/composables/useShop'
import { isInvalidDiscountError, priceErrorMessage } from '~/utils/apiError'

/**
 * The buyer's cart priced by the API, with the discount code they applied.
 *
 * A code can stop fitting as the cart changes: a fixed amount can be more than
 * what is left. The cart is then priced without it, the reason is shown, and
 * the code stays attached, so adding items brings it back.
 */
export function useShopCartQuote(
  shopId: Readonly<Ref<string>>,
  lines: Readonly<Ref<CartLine[]>>,
  buyer: () => string | undefined
) {
  const { t } = useI18n()
  const api = useShopApi()

  /** The cart priced by the API, in every accepted currency. */
  const quote = ref<ShopQuote | null>(null)
  const quoteBusy = ref(false)
  const quoteError = ref('')
  const discountInput = ref('')
  const discountBusy = ref(false)
  const discountError = ref('')
  const appliedDiscount = ref<AppliedDiscount | null>(null)

  /** The code to pay with: none when the price on screen is without it. */
  const payableCode = computed(() =>
    quote.value && !quote.value.discount ? undefined : appliedDiscount.value?.code
  )

  let quoteTimer: ReturnType<typeof setTimeout> | null = null
  let quoteSeq = 0

  function stopTimer() {
    if (quoteTimer) clearTimeout(quoteTimer)
    quoteTimer = null
  }

  /** The cart as the API takes it: ids and quantities, never a price. */
  function invoiceLines() {
    return lines.value.map(line => ({
      variant_id: line.variant.id,
      quantity: line.quantity
    }))
  }

  async function ask(code?: string): Promise<ShopQuote> {
    return await api.shopQuote(shopId.value, invoiceLines(), code, buyer())
  }

  function discountRefusal(error: unknown): string {
    return isInvalidDiscountError(error)
      ? t('shopMenu.discountInvalid')
      : priceErrorMessage(error, t, t('shopMenu.discountFailed'))
  }

  async function loadQuote() {
    const code = appliedDiscount.value?.code
    const seq = ++quoteSeq
    if (!lines.value.length) {
      quote.value = null
      quoteBusy.value = false
      quoteError.value = ''
      return
    }
    quoteBusy.value = true
    quoteError.value = ''
    try {
      let refusal = ''
      const answer = await ask(code).catch(async (error) => {
        // Only a refusal is worth asking again without the code. When the cart
        // itself is what was refused, this fails too and says so below.
        if (!code || (error as { statusCode?: number }).statusCode !== 400) throw error
        refusal = discountRefusal(error)
        return await ask()
      })
      if (seq !== quoteSeq) return
      quote.value = answer
      if (code) discountError.value = refusal
      if (answer.discount) appliedDiscount.value = answer.discount
    } catch (error) {
      if (seq !== quoteSeq) return
      quote.value = null
      quoteError.value = priceErrorMessage(error, t, t('shopMenu.quoteFailure'))
    } finally {
      if (seq === quoteSeq) quoteBusy.value = false
    }
  }

  // A changed cart makes the old quote stale at once. The request waits a moment
  // so tapping a counter several times asks once for the final quantity.
  watch(
    () => lines.value.map(line => `${line.variant.id}:${line.quantity}`).join('|'),
    (key) => {
      stopTimer()
      // Any request for the old cart, a quote or a code, is now stale.
      quoteSeq++
      quote.value = null
      quoteError.value = ''
      discountError.value = ''
      discountBusy.value = false
      if (!key) {
        quoteBusy.value = false
        appliedDiscount.value = null
        discountInput.value = ''
        return
      }
      quoteBusy.value = true
      quoteTimer = setTimeout(() => {
        quoteTimer = null
        void loadQuote()
      }, 250)
    }
  )

  onScopeDispose(stopTimer)

  async function applyDiscount(code: string) {
    const trimmed = code.trim()
    if (!trimmed || !lines.value.length || discountBusy.value) return
    stopTimer()
    discountBusy.value = true
    discountError.value = ''
    quoteError.value = ''
    const seq = ++quoteSeq
    let refusal = ''
    try {
      const answer = await ask(trimmed)
      if (seq !== quoteSeq) return
      if (answer.discount) {
        quote.value = answer
        appliedDiscount.value = answer.discount
        discountInput.value = ''
      } else {
        refusal = t('shopMenu.discountInvalid')
      }
    } catch (error) {
      if (seq !== quoteSeq) return
      refusal = discountRefusal(error)
    }
    discountBusy.value = false
    quoteBusy.value = false
    // A quick code entry can cancel the cart's own quote; restore it so the
    // totals never stay blank after a rejected code.
    discountError.value = refusal
    if (refusal && !quote.value) await loadQuote()
  }

  function removeDiscount() {
    stopTimer()
    appliedDiscount.value = null
    discountError.value = ''
    quote.value = null
    quoteError.value = ''
    void loadQuote()
  }

  /** Forgets the quote and the code, for a cart that was emptied. */
  function reset() {
    stopTimer()
    quoteSeq++
    appliedDiscount.value = null
    discountInput.value = ''
    discountError.value = ''
    discountBusy.value = false
    quote.value = null
    quoteError.value = ''
    quoteBusy.value = false
  }

  return {
    quote, quoteBusy, quoteError,
    discountInput, discountBusy, discountError, appliedDiscount, payableCode,
    invoiceLines, applyDiscount, removeDiscount, reset
  }
}
