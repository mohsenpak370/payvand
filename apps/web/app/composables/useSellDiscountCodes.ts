import type { DiscountCode } from '~/composables/usePaymentApi'

export function useSellDiscountCodes() {
  const { t } = useI18n()
  const api = usePaymentApi()

  const discounts = ref<DiscountCode[]>([])
  // Whether this payment lets the buyer apply one of the seller's codes. Off
  // by default: a seller who attached a code has already decided the price.
  const allowDiscounts = ref(false)

  // A code carried by the invoice itself: written into its QR, priced here from
  // the seller's own list, and applied by the buyer's screen without typing.
  // `NONE` rather than '': the select control reserves the empty string for its
  // placeholder and refuses it as an option value.
  const NONE = 'none'
  const discountCode = ref(NONE)

  const selectedDiscount = computed(
    () => discounts.value.find(code => code.code === discountCode.value) ?? null
  )

  const discountOptions = computed(() => [
    { label: t('sell.discountNone'), value: NONE },
    ...discounts.value.map(code => ({
      label: t('sell.discountOption', { code: code.code, percent: code.percent_off }),
      value: code.code
    }))
  ])

  async function loadDiscounts() {
    try {
      discounts.value = await api.listDiscounts()
    } catch {
      // Signed out elsewhere — the middleware already guards this page.
    }
  }

  return {
    discounts,
    allowDiscounts,
    discountCode,
    selectedDiscount,
    discountOptions,
    loadDiscounts
  }
}
