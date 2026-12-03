<script setup lang="ts">
// A shop, as its customers see it: the menu, a basket, and a payment of their
// own. Reached by scanning the code the shop prints, so it asks for no account —
// the buyer picks what they want and pays straight from the shop's page.
//
// Nothing here decides a price. The page sends the variant ids and quantities,
// and the API answers with an invoice priced from the shop's own rows, which is
// then handed to the same checkout every other code uses.
//
// The page owns the flow — load, browse, pay, receipt — and the pieces live
// next door: `useShopMenuBrowse` (search, shelf, sort), `useShopBasket`,
// `useShopMenuMeta` (link previews), and the `ShopMenu*` components.
import type { Product } from '~/composables/useShop'

definePageMeta({ layout: 'blank' })

// The page marks which state it rendered (`data-shop-state`), so a check can
// tell a menu from the failure card without knowing this shop's name or copy.

const { t } = useI18n()

const route = useRoute()
const shopId = computed(() => String(route.params.id ?? ''))

const api = useShopApi()
const funnel = useFunnel()

const { shop, pending: loading, error: loadError, failureReason, refresh: refreshMenu } = useShopMenu(shopId)
const loadFailure = computed(() =>
  failureReason.value || (loadError.value ? apiErrorMessage(loadError.value, t('shopMenu.loadFailure')) : '')
)

const products = computed(() => shop.value?.products ?? [])
const currency = computed(() => shop.value?.currency ?? 'sol')

const { query, category, sort, categories, visibleProducts, groups, showProductImages, showAll } = useShopMenuBrowse(products)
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

async function pay() {
  const lines = basket.lines.value
  if (!lines.length || creating.value) return
  creating.value = true
  payFailure.value = ''
  try {
    const created = await api.shopInvoice(
      shopId.value,
      lines.map(line => ({
        variant_id: line.variant.id,
        quantity: line.quantity
      }))
    )
    funnel.capture('shop_invoice_created', {
      currency: currency.value,
      line_count: lines.length
    })
    payload.value = created.qrPayload
    invoiceId.value = created.payment.id
    basket.clear()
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
  <div class="flex min-h-[100svh] flex-col">
    <main class="flex flex-1 justify-center px-5 py-8">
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
          @settled="receiptReady = true"
        />
        <ShopMenuReceipt
          v-if="receiptReady"
          :shop-id="shopId"
          :invoice-id="invoiceId"
        />
      </div>

      <div
        v-else
        class="w-full max-w-2xl"
      >
        <p
          v-if="loading"
          data-shop-state="loading"
          class="py-16 text-center text-sm text-muted"
        >
          {{ $t('shopMenu.loading') }}
        </p>

        <div
          v-else-if="loadFailure"
          data-shop-state="failure"
          class="flex flex-col items-center gap-2 py-16 text-center"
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
          />

          <ShopMenuFilters
            v-if="products.length > 1"
            v-model:query="query"
            v-model:category="category"
            v-model:sort="sort"
            :categories="categories"
            :product-count="products.length"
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

              <div class="overflow-hidden rounded-2xl border border-default">
                <ShopMenuProduct
                  v-for="product in group.products"
                  :key="product.id"
                  :product="product"
                  :currency="currency"
                  :show-image="showProductImages"
                  :quantities="basket.quantities"
                  :basket-full="basket.full.value"
                  @change="basket.change"
                  @zoom="zoomed = $event"
                />
              </div>
            </section>
          </div>

          <ShopMenuBasket
            :total="basket.total.value"
            :currency="currency"
            :line-count="basket.lines.value.length"
            :full="basket.full.value"
            :creating="creating"
            :failure="payFailure"
            @pay="pay"
            @clear="basket.clear"
          />
        </template>
      </div>
    </main>

    <ShopMenuImageModal v-model:product="zoomed" />

    <footer class="border-t border-default px-5 py-5 text-center text-xs text-muted">
      {{ $t('checkout.poweredBy') }}
      <NuxtLink
        to="/"
        class="font-medium text-primary underline-offset-4 hover:underline"
      >
        {{ $t('app.brandWord.lead') }}{{ $t('app.brandWord.rest') }}
      </NuxtLink>
    </footer>
  </div>
</template>
