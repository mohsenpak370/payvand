<script setup lang="ts">
// A shop, as its customers see it: the menu, a cart, and a payment of their
// own. Reached by scanning the code the shop prints, so it asks for no account —
// the buyer picks what they want and pays straight from the shop's page.
//
// Nothing here decides a price. The page sends the variant ids and quantities,
// and the API answers with a quote and then an invoice priced from the shop's
// own rows, which is then handed to the same checkout every other code uses.
//
// The page owns the flow — load, browse, pay, receipt — and the pieces live
// next door: `useShopMenuBrowse` (search, shelf, sort), `useShopBasket`,
// `useShopMenuMeta` (link previews), and the `ShopMenu*` components.
//
// The seller's chosen look is applied on the page root: the accent drives
// Nuxt UI's primary variables, the font sets the family, and the theme paints
// the surface. On desktop the menu gets the room and the cart sits in a sticky
// column beside it; on a phone the cart opens from a bar at the bottom.
import type { AppliedDiscount, Product, ShopQuote } from '~/composables/useShop'
import { priceInCurrency } from '~/composables/useShop'
import { resolveAcceptedCurrencies } from '#shared/shop'
import type { SupportedCurrency } from '~/composables/usePaymentApi'
import { discountedLamports } from '~/composables/usePaymentApi'
import { isInvalidDiscountError } from '~/utils/apiError'
import {
  resolveShopAppearance,
  shopAccentStyle,
  shopFontClass,
  shopSurfaceStyle
} from '~/utils/shopTheme'

definePageMeta({ layout: 'blank' })

// The page marks which state it rendered (`data-shop-state`), so a check can
// tell a menu from the failure card without knowing this shop's name or copy.

const { t } = useI18n()

const route = useRoute()
const shopId = computed(() => String(route.params.id ?? ''))

const api = useShopApi()
const funnel = useFunnel()
const { publicKey: buyerWallet } = useSolanaWallet()

const { shop, pending: loading, error: loadError, failureReason, refresh: refreshMenu } = useShopMenu(shopId)
const loadFailure = computed(() =>
  failureReason.value || (loadError.value ? apiErrorMessage(loadError.value, t('shopMenu.loadFailure')) : '')
)

const products = computed(() => shop.value?.products ?? [])
const currency = computed(() => shop.value?.currency ?? 'sol')

/** The currencies the shop accepts, always including its pricing currency. */
const acceptedCurrencies = computed<SupportedCurrency[]>(() =>
  resolveAcceptedCurrencies(shop.value?.accepted_currencies, currency.value)
)

/** The currency the buyer picked in the cart, or null until they pick one. */
const pickedCurrency = ref<SupportedCurrency | null>(null)
/** The pricing currency is the default payment choice, and always accepted. */
const selectedCurrency = computed<SupportedCurrency>(() => {
  const picked = pickedCurrency.value
  return picked && acceptedCurrencies.value.includes(picked)
    ? picked
    : currency.value
})

function selectCurrency(next: SupportedCurrency) {
  if (acceptedCurrencies.value.includes(next)) pickedCurrency.value = next
}

/** The shop's chosen look, with classic defaults for an older response. */
const appearance = computed(() => resolveShopAppearance(shop.value))

// The shop's chosen colour scheme overrides the visitor's for this page only;
// the visitor's preference is restored when they leave.
const colorMode = useColorMode()
const previousColorModePreference = colorMode.preference
watch(() => appearance.value.color_mode, (mode) => {
  colorMode.preference = mode === 'light' || mode === 'dark' ? mode : 'system'
}, { immediate: true })
onUnmounted(() => {
  colorMode.preference = previousColorModePreference
})
const fontClass = computed(() => shopFontClass(appearance.value.font))
/** Accent variables plus the chosen theme's surface wash on the page root. */
const rootStyle = computed(() => ({
  ...shopAccentStyle(appearance.value.accent),
  ...shopSurfaceStyle(appearance.value.theme)
}))

const { query, category, sort, categories, allCount, visibleProducts, groups, showProductImages, showAll } = useShopMenuBrowse(products)
const basket = useShopBasket(products)

useShopMenuMeta(shopId, shop)

// A menu that did not load is stage 1's drop-out: the buyer never saw a price.
watch(loadError, (value) => {
  if (!value) return
  funnel.capture('checkout_failed', { stage: 'load', reason: checkoutFailure(value, '').code })
})

// The funnel's first stage: the menu resolved, so somebody opened the shop.
// Counts and a currency only — never the shop's name, its items or a buyer.
watch(shop, (value) => {
  if (!value) return
  funnel.capture('shop_menu_viewed', {
    currency: value.currency || 'sol',
    product_count: value.products?.length ?? 0
  })
}, { immediate: true })

/** The product whose picture is open full size, if any. */
const zoomed = ref<Product | null>(null)

const creating = ref(false)
const payFailure = ref('')
/** The invoice this visit made, once the buyer asked for one. */
const payload = ref('')
/** Its address, which the receipt endpoint names to find it again. */
const invoiceId = ref('')
/** Whether the checkout has seen that invoice settle. */
const receiptReady = ref(false)

/** The cart priced by the API, in every accepted currency. */
const quote = ref<ShopQuote | null>(null)
const quoteBusy = ref(false)
const quoteError = ref('')
const discountInput = ref('')
const discountBusy = ref(false)
const discountError = ref('')
const appliedDiscount = ref<AppliedDiscount | null>(null)
/** The phone's cart sheet. The desktop cart is always in its column. */
const cartOpen = ref(false)

let quoteTimer: ReturnType<typeof setTimeout> | null = null
let quoteSeq = 0

function invoiceLines() {
  return basket.lines.value.map(line => ({
    variant_id: line.variant.id,
    quantity: line.quantity
  }))
}

async function loadQuote(code = appliedDiscount.value?.code) {
  const items = invoiceLines()
  const seq = ++quoteSeq
  if (!items.length) {
    quote.value = null
    quoteBusy.value = false
    quoteError.value = ''
    return
  }
  quoteBusy.value = true
  quoteError.value = ''
  try {
    const answer = await api.shopQuote(shopId.value, items, code, buyerWallet.value?.toString())
    if (seq !== quoteSeq) return
    quote.value = answer
    if (answer.discount) appliedDiscount.value = answer.discount
    else if (!code) appliedDiscount.value = null
  } catch (error) {
    if (seq !== quoteSeq) return
    quote.value = null
    quoteError.value = apiErrorMessage(error, t('shopMenu.quoteFailure'))
  } finally {
    if (seq === quoteSeq) quoteBusy.value = false
  }
}

// A changed cart makes the old quote stale at once. The request waits a moment
// so tapping a counter several times asks once for the final quantity.
watch(
  () => basket.lines.value.map(line => `${line.variant.id}:${line.quantity}`).join('|'),
  (key) => {
    if (quoteTimer) {
      clearTimeout(quoteTimer)
      quoteTimer = null
    }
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

onUnmounted(() => {
  if (quoteTimer) clearTimeout(quoteTimer)
})

async function applyDiscount(code: string) {
  const trimmed = code.trim()
  const items = invoiceLines()
  if (!trimmed || !items.length || discountBusy.value) return
  if (quoteTimer) {
    clearTimeout(quoteTimer)
    quoteTimer = null
  }
  discountBusy.value = true
  discountError.value = ''
  quoteError.value = ''
  const seq = ++quoteSeq
  try {
    const answer = await api.shopQuote(shopId.value, items, trimmed, buyerWallet.value?.toString())
    if (seq !== quoteSeq) return
    if (!answer.discount) {
      discountError.value = t('shopMenu.discountInvalid')
      discountBusy.value = false
      quoteBusy.value = false
      if (!quote.value) void loadQuote()
      return
    }
    quote.value = answer
    appliedDiscount.value = answer.discount
    discountInput.value = ''
  } catch (error) {
    if (seq !== quoteSeq) return
    discountError.value = isInvalidDiscountError(error)
      ? t('shopMenu.discountInvalid')
      : apiErrorMessage(error, t('shopMenu.discountFailed'))
    // A quick code entry can cancel the cart's own quote; restore it so the
    // totals never stay blank after a rejected code.
    discountBusy.value = false
    quoteBusy.value = false
    if (!quote.value) void loadQuote()
  } finally {
    if (seq === quoteSeq) {
      discountBusy.value = false
      quoteBusy.value = false
    }
  }
}

function removeDiscount() {
  if (quoteTimer) {
    clearTimeout(quoteTimer)
    quoteTimer = null
  }
  appliedDiscount.value = null
  discountError.value = ''
  quote.value = null
  quoteError.value = ''
  void loadQuote()
}

function clearCart() {
  if (quoteTimer) {
    clearTimeout(quoteTimer)
    quoteTimer = null
  }
  basket.clear()
  appliedDiscount.value = null
  discountInput.value = ''
  discountError.value = ''
  discountBusy.value = false
  quote.value = null
  quoteError.value = ''
  payFailure.value = ''
  quoteSeq++
  quoteBusy.value = false
}

const cartProps = computed(() => ({
  lines: basket.lines.value,
  currency: currency.value,
  acceptedCurrencies: acceptedCurrencies.value,
  selectedCurrency: selectedCurrency.value,
  quote: quote.value,
  quoteBusy: quoteBusy.value,
  quoteError: quoteError.value,
  discount: appliedDiscount.value,
  discountInput: discountInput.value,
  discountBusy: discountBusy.value,
  discountError: discountError.value,
  full: basket.full.value,
  creating: creating.value,
  failure: payFailure.value
}))

/** The total the phone's bottom bar shows, in the chosen payment currency. */
const previewTotal = computed(() => {
  const option = quote.value?.options.find(item => item.currency === selectedCurrency.value)
  if (option) return priceInCurrency(option.total, option.currency)
  const raw = basket.total.value
  let amount = raw
  if (appliedDiscount.value) {
    const discount = appliedDiscount.value
    if (discount.percent_off === 0) {
      amount = Math.max(1, raw - (discount.amount_off ?? 0))
    } else {
      amount = discountedLamports(raw, discount.percent_off)
      if (discount.max_discount) {
        amount = Math.min(raw, Math.max(amount, raw - discount.max_discount))
      }
    }
  }
  return priceInCurrency(amount, currency.value)
})

async function pay() {
  const lines = basket.lines.value
  if (!lines.length || creating.value) return
  creating.value = true
  payFailure.value = ''
  try {
    const created = await api.shopInvoice(
      shopId.value,
      invoiceLines(),
      appliedDiscount.value?.code,
      buyerWallet.value?.toString()
    )
    funnel.capture('shop_invoice_created', {
      currency: selectedCurrency.value,
      line_count: lines.length
    })
    payload.value = created.qrPayload
    invoiceId.value = created.payment.id
    cartOpen.value = false
    clearCart()
  } catch (error) {
    payFailure.value = apiErrorMessage(error, t('shopMenu.payFailure'))
    funnel.capture('checkout_failed', {
      stage: 'price',
      reason: checkoutFailure(error, payFailure.value).code
    })
  } finally {
    creating.value = false
  }
}

function backToMenu() {
  payload.value = ''
  invoiceId.value = ''
  payFailure.value = ''
  receiptReady.value = false
  void refreshMenu()
}
</script>

<template>
  <div
    class="flex min-h-[100svh] flex-col"
    :class="fontClass"
    :style="rootStyle"
    :data-shop-theme="appearance.theme"
    :data-shop-layout="appearance.layout"
  >
    <main class="flex flex-1 flex-col items-center px-5 py-8">
      <!-- The checkout owns the page once an invoice exists: the buyer's next
           step is paying, not browsing. -->
      <div
        v-if="payload"
        class="w-full max-w-lg"
      >
        <button
          type="button"
          class="mb-3 flex items-center gap-1.5 text-sm font-medium text-muted underline-offset-4 hover:text-default hover:underline"
          @click="backToMenu"
        >
          <UIcon
            name="i-lucide-arrow-left"
            class="size-4"
          />
          {{ $t('shopMenu.backToMenu') }}
        </button>
        <PaymentCheckout
          :source="payload"
          :footer="false"
          :initial-currency="selectedCurrency"
          @settled="receiptReady = true"
        />
        <ShopMenuReceipt
          v-if="receiptReady"
          :shop-id="shopId"
          :invoice-id="invoiceId"
        />
        <ShopMenuRating
          v-if="receiptReady"
          :key="invoiceId"
          :shop-id="shopId"
          :invoice-id="invoiceId"
        />
      </div>

      <div
        v-else
        class="flex w-full max-w-6xl flex-1 flex-col"
      >
        <p
          v-if="loading"
          data-shop-state="loading"
          class="mx-auto max-w-lg py-16 text-center text-sm text-muted"
        >
          {{ $t('shopMenu.loading') }}
        </p>

        <div
          v-else-if="loadFailure"
          data-shop-state="failure"
          class="mx-auto flex max-w-lg flex-col items-center gap-2 py-16 text-center"
        >
          <UIcon
            name="i-lucide-store"
            class="size-8 text-muted"
          />
          <h1 class="text-base font-semibold">
            {{ $t('shopMenu.failureTitle') }}
          </h1>
          <p class="text-sm text-muted">
            {{ loadFailure }}
          </p>
        </div>

        <template v-else-if="shop">
          <ShopMenuHeader
            data-shop-state="menu"
            :shop="shop"
            :currency="currency"
            :theme="appearance.theme"
            :accent="appearance.accent"
            :pattern="appearance.pattern"
          />

          <div class="grid gap-6 lg:grid-cols-[minmax(0,1fr)_20rem] lg:items-start">
            <div class="min-w-0">
              <ShopMenuFilters
                v-if="products.length > 1"
                v-model:query="query"
                v-model:category="category"
                v-model:sort="sort"
                :categories="categories"
                :product-count="allCount"
              />

              <p
                v-if="!products.length"
                class="rounded-xl border border-default p-6 text-center text-sm text-muted"
              >
                {{ $t('shopMenu.emptyMenu') }}
              </p>

              <p
                v-else-if="!visibleProducts.length"
                class="rounded-2xl border border-dashed border-default p-8 text-center text-sm text-muted"
              >
                {{ $t('shopMenu.noResults') }}
                <UButton
                  :label="$t('shopMenu.allItems')"
                  size="xs"
                  color="neutral"
                  variant="link"
                  class="ms-1"
                  @click="showAll"
                />
              </p>

              <div
                v-else
                class="flex flex-col gap-6"
              >
                <section
                  v-for="group in groups"
                  :key="group.category"
                  class="flex flex-col gap-2"
                >
                  <h2
                    v-if="group.category"
                    class="text-xs font-medium tracking-wide text-muted uppercase"
                  >
                    {{ group.category }}
                  </h2>

                  <div
                    :class="appearance.layout === 'grid'
                      ? 'grid gap-3 sm:grid-cols-2 xl:grid-cols-3'
                      : 'overflow-hidden rounded-2xl border border-default'"
                  >
                    <ShopMenuProduct
                      v-for="product in group.products"
                      :key="product.id"
                      :product="product"
                      :currency="currency"
                      :show-image="showProductImages"
                      :quantities="basket.quantities"
                      :basket-full="basket.full.value"
                      :layout="appearance.layout"
                      @change="basket.change"
                      @zoom="zoomed = $event"
                    />
                  </div>
                </section>
              </div>
            </div>

            <!-- On a wide screen the full cart sits in a sticky column beside
                 the menu. On a phone it opens from the bar below. -->
            <aside class="hidden min-w-0 lg:sticky lg:top-4 lg:block">
              <ShopMenuBasket
                v-bind="cartProps"
                @change="basket.change"
                @remove="basket.remove"
                @clear="clearCart"
                @pay="pay"
                @apply-discount="applyDiscount"
                @remove-discount="removeDiscount"
                @update:selected-currency="selectCurrency"
                @update:discount-input="discountInput = $event"
              />
            </aside>
          </div>

          <!-- Phone cart summary: count and total stay at the bottom of the
               screen while the menu scrolls; tapping it opens the full cart. -->
          <div
            v-if="basket.lines.value.length"
            class="sticky bottom-4 z-20 mt-auto pt-4 lg:hidden"
          >
            <div class="flex items-center justify-between gap-3 rounded-2xl border border-default bg-default p-3 shadow-lg">
              <div class="min-w-0">
                <p class="text-xs text-muted">
                  {{ $t('shopMenu.items', { count: basket.lines.value.length }) }}
                </p>
                <p class="text-base font-semibold tabular-nums">
                  {{ previewTotal }}
                </p>
              </div>
              <UButton
                :label="$t('shopMenu.viewCart')"
                icon="i-lucide-shopping-cart"
                size="lg"
                @click="cartOpen = true"
              />
            </div>
          </div>
        </template>
      </div>
    </main>

    <ShopMenuImageModal v-model:product="zoomed" />

    <UModal
      v-model:open="cartOpen"
      :title="$t('shopMenu.cartTitle')"
      :ui="{ content: 'sm:max-w-md' }"
    >
      <template #body>
        <ShopMenuBasket
          v-bind="cartProps"
          @change="basket.change"
          @remove="basket.remove"
          @clear="clearCart"
          @pay="pay"
          @apply-discount="applyDiscount"
          @remove-discount="removeDiscount"
          @update:selected-currency="selectCurrency"
          @update:discount-input="discountInput = $event"
        />
      </template>
    </UModal>

    <footer class="flex flex-wrap items-center justify-center gap-2 border-t border-default px-5 py-5 text-center text-xs text-muted">
      <span>
        {{ $t('checkout.poweredBy') }}
        <NuxtLink
          to="/"
          class="font-medium text-primary underline-offset-4 hover:underline"
        >
          {{ $t('app.brandWord.lead') }}{{ $t('app.brandWord.rest') }}
        </NuxtLink>
      </span>
      <span aria-hidden="true">·</span>
      <ShopReportForm :shop-id="shopId" />
    </footer>
  </div>
</template>
