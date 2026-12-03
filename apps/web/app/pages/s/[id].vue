<script setup lang="ts">
// A shop, as its customers see it: the menu, a basket, and a payment of their
// own. Reached by scanning the code the shop prints, so it asks for no account —
// the buyer picks what they want and pays straight from the shop's page.
//
// Nothing here decides a price. The page sends the variant ids and quantities,
// and the API answers with an invoice priced from the shop's own rows, which is
// then handed to the same checkout every other code uses.
import type { ProductSort } from '~/composables/useShop'
import {
  filterProducts,
  hasProductImages,
  menuGroups,
  priceInCurrency,
  sortProducts,
  variantLabel
} from '~/composables/useShop'
import { shopTint } from '~/utils/shopBrand'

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

// A menu that did not load is stage 1's drop-out: the buyer never saw a price.
watch(loadError, (value) => {
  if (!value) return
  funnel.capture('checkout_failed', { stage: 'load', reason: checkoutFailure(value, '').code })
})

/** How many of each variant the buyer picked, keyed by variant id. */
const quantities = reactive<Record<string, number>>({})

const creating = ref(false)
const payFailure = ref('')
/** The invoice this visit made, once the buyer asked for one. */
const payload = ref('')
/** Its address, which the receipt endpoint names to find it again. */
const invoiceId = ref('')
/** Whether the checkout has seen that invoice settle. */
const receiptReady = ref(false)
const receiptEmail = ref('')
const sendingReceipt = ref(false)
const receiptSent = ref(false)
const receiptFailure = ref('')

const currency = computed(() => shop.value?.currency ?? 'sol')

/** What the buyer is looking for, and which shelf they are on. */
const query = ref('')
const category = ref('')

/** How the buyer has ordered the menu; `menu` is the seller's own order. */
const sort = ref<ProductSort>('menu')

const sortOptions = computed<{ label: string, value: ProductSort }[]>(() => [
  { label: t('shopMenu.sortMenu'), value: 'menu' },
  { label: t('shopMenu.sortPriceAsc'), value: 'price-asc' },
  { label: t('shopMenu.sortPriceDesc'), value: 'price-desc' },
  { label: t('shopMenu.sortName'), value: 'name' }
])

/** The shelves this shop uses, with how many products each holds. */
const categories = computed(() => {
  const counts = new Map<string, number>()
  for (const product of shop.value?.products ?? []) {
    if (product.category) counts.set(product.category, (counts.get(product.category) ?? 0) + 1)
  }
  return [...counts].map(([name, count]) => ({ name, count }))
})

/** The menu the search and the shelf leave — what the buyer reads. */
const visibleProducts = computed(() =>
  filterProducts(shop.value?.products ?? [], query.value, category.value)
)

/**
 * The same menu in the buyer's order, shelf by shelf: a sort rearranges the
 * products inside each heading, never the headings themselves, so the menu
 * keeps its shape however it is ordered.
 */
const groups = computed(() =>
  menuGroups(visibleProducts.value).map(group => ({
    ...group,
    products: sortProducts(group.products, sort.value)
  }))
)

/**
 * Pictures appear for every product only once one of them has one; otherwise
 * the menu is text, and a plate among plain rows would read as a missing image
 * rather than as a design. Read from the whole menu, so the rows keep their
 * shape as the buyer narrows it.
 */
const showProductImages = computed(() => hasProductImages(shop.value?.products ?? []))

function showAll() {
  query.value = ''
  category.value = ''
}

/** The shop's tint, from its id: the same on every visit, and no field. */
const tint = computed(() => shopTint(shopId.value))

// The funnel's first stage: the menu resolved, so somebody opened the shop.
// Counts and a currency only — never the shop's name, its items or a buyer.
watch(shop, (value) => {
  if (!value) return
  funnel.capture('shop_menu_viewed', {
    currency: value.currency || 'sol',
    product_count: value.products?.length ?? 0
  })
}, { immediate: true })

// Per-shop metadata for unfurling. Built from the prefetched menu; a failed
// prefetch degrades to the generic shop title, never a 500.
const siteUrl = String(useRuntimeConfig().public.siteUrl ?? '').replace(/\/+$/, '')
const shopName = computed(() => shop.value?.name?.trim() || '')
const title = computed(() =>
  shopName.value ? `${shopName.value} · Payvand` : t('shopMenu.metaTitle')
)
function collapse(text: string): string {
  return text.replace(/\s+/g, ' ').trim()
}
const description = computed(() => {
  const raw = collapse(shop.value?.description ?? '')
  if (raw) return raw.length > 160 ? `${raw.slice(0, 159)}…` : raw
  return t('shopMenu.metaDescription', { shop: shopName.value || t('shopMenu.metaTitle') })
})
const ogImage = computed(() => `${siteUrl}/og/shop/${encodeURIComponent(shopId.value)}.png`)

useHead({
  meta: [{ name: 'robots', content: 'noindex, follow' }]
})

useSeoMeta({
  title,
  description,
  ogTitle: title,
  ogDescription: description,
  ogImage,
  ogImageAlt: description,
  ogImageWidth: 1200,
  ogImageHeight: 630,
  ogImageType: 'image/png',
  ogType: 'website',
  ogSiteName: 'Payvand',
  twitterCard: 'summary_large_image',
  twitterTitle: title,
  twitterDescription: description,
  twitterImage: ogImage
})

/** Every variant on the menu, with the product it belongs to. */
const options = computed(() =>
  (shop.value?.products ?? []).flatMap(product =>
    product.variants.map(variant => ({ product, variant }))
  )
)

const lines = computed(() =>
  options.value
    .filter(option => !(option.product.sold_out ?? false))
    .map(option => ({ ...option, quantity: quantities[option.variant.id] ?? 0 }))
    .filter(line => line.quantity > 0)
)

const total = computed(() =>
  lines.value.reduce(
    (sum, line) => sum + line.variant.resolved_price_lamports * line.quantity,
    0
  )
)

/** Mirrors `MAX_ITEMS` in the API: more lines than this would not scan. */
const MAX_LINES = 8

function quantityOf(variantId: string): number {
  return quantities[variantId] ?? 0
}

function change(variantId: string, delta: number) {
  // A sold-out product cannot be ordered, even from a stale basket.
  const option = options.value.find(item => item.variant.id === variantId)
  if (option?.product.sold_out) return
  // Zero is a value, not an absent key: a line disappears from the basket by
  // being zero, which keeps every write an assignment.
  quantities[variantId] = Math.max(0, Math.min(99, quantityOf(variantId) + delta))
}

function clearBasket() {
  for (const key of Object.keys(quantities)) quantities[key] = 0
}

async function pay() {
  if (!lines.value.length || creating.value) return
  creating.value = true
  payFailure.value = ''
  try {
    const created = await api.shopInvoice(
      shopId.value,
      lines.value.map(line => ({
        variant_id: line.variant.id,
        quantity: line.quantity
      }))
    )
    funnel.capture('shop_invoice_created', {
      currency: currency.value,
      line_count: lines.value.length
    })
    payload.value = created.qrPayload
    invoiceId.value = created.payment.id
    clearBasket()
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
  receiptEmail.value = ''
  receiptSent.value = false
  receiptFailure.value = ''
  void refreshMenu()
}

/**
 * Asks the API to email this invoice's receipt. The address lives in this
 * component and nowhere else: no storage, no URL, no analytics. A failure
 * keeps it typed, so trying again is one tap.
 */
async function sendReceipt() {
  if (sendingReceipt.value || receiptSent.value) return
  sendingReceipt.value = true
  receiptFailure.value = ''
  try {
    await api.emailReceipt(shopId.value, {
      invoice: invoiceId.value,
      email: receiptEmail.value.trim()
    })
    receiptSent.value = true
  } catch (error) {
    receiptFailure.value = apiErrorMessage(error, t('shopMenu.receiptFailure'))
  } finally {
    sendingReceipt.value = false
  }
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

        <!--
          The buyer has proof of payment before this appears: the email is
          asked for after settlement, never before, so an abandoned invoice
          collects no address.
        -->
        <div
          v-if="receiptReady"
          class="mt-4 rounded-xl border border-default p-4"
        >
          <h2 class="text-sm font-semibold">
            {{ $t('shopMenu.receiptTitle') }}
          </h2>
          <p class="mt-1 text-xs text-muted">
            {{ $t('shopMenu.receiptHelp') }}
          </p>

          <p
            v-if="receiptSent"
            class="mt-3 flex items-center gap-1.5 text-sm"
          >
            <UIcon
              name="i-lucide-check"
              class="size-4 text-success"
            />
            {{ $t('shopMenu.receiptSent') }}
          </p>

          <form
            v-else
            class="mt-3 flex flex-col gap-2"
            @submit.prevent="sendReceipt"
          >
            <UFormField :label="$t('shopMenu.receiptLabel')">
              <UInput
                v-model="receiptEmail"
                type="email"
                autocomplete="email"
                required
                class="w-full"
              />
            </UFormField>
            <UAlert
              v-if="receiptFailure"
              color="error"
              variant="subtle"
              icon="i-lucide-circle-alert"
              :description="receiptFailure"
            />
            <UButton
              type="submit"
              :label="$t('shopMenu.receiptSend')"
              icon="i-lucide-mail"
              block
              :loading="sendingReceipt"
              :disabled="!receiptEmail.trim()"
            />
          </form>
        </div>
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
          <header
            data-shop-state="menu"
            class="relative mb-5 overflow-hidden rounded-2xl border border-default p-5"
          >
            <!-- The shop's tint bled into a corner, so the header reads as a
                 brand without needing a logo the shop never uploaded. -->
            <div
              class="pointer-events-none absolute -end-10 -top-12 size-40 rounded-full bg-gradient-to-br opacity-20 blur-2xl"
              :class="tint"
              aria-hidden="true"
            />

            <div class="relative flex items-start gap-4">
              <!-- The shop's picture, or its monogram where that link has
                   nothing behind it: a menu with a broken image is worse. -->
              <RemoteImage
                :src="shop.image_url"
                :name="shop.name"
                :seed="shop.id"
                :alt="shop.name"
                class="size-14 shrink-0 rounded-2xl shadow-sm"
              />

              <div class="min-w-0 flex-1">
                <h1 class="text-2xl leading-tight font-semibold tracking-tight break-words">
                  {{ shop.name }}
                </h1>
                <p
                  v-if="shop.description"
                  class="mt-1 text-sm text-muted"
                >
                  {{ shop.description }}
                </p>
                <div class="mt-3 flex flex-wrap items-center gap-2">
                  <UBadge
                    color="neutral"
                    variant="subtle"
                    size="sm"
                  >
                    {{ $t('shopMenu.pricesIn', { currency: currency.toUpperCase() }) }}
                  </UBadge>
                  <UBadge
                    v-if="shop.products.length"
                    color="neutral"
                    variant="subtle"
                    size="sm"
                  >
                    {{ $t('shopMenu.items', { count: shop.products.length }) }}
                  </UBadge>
                </div>
              </div>
            </div>
          </header>

          <!-- Finding one item on a long menu is the buyer's first task, so the
               search, the shelves and the order stay above the list, and narrow
               or rearrange it as they are used. -->
          <div
            v-if="shop.products.length > 1"
            class="sticky top-2 z-10 mb-4 flex flex-col gap-2 rounded-2xl bg-default/90 p-2 backdrop-blur"
          >
            <UInput
              v-model="query"
              icon="i-lucide-search"
              size="lg"
              class="w-full"
              :placeholder="$t('shopMenu.searchPlaceholder')"
            />

            <div class="flex items-center gap-2">
              <!-- A shelf is a choice, and each carries how many products it
                   holds, so the buyer can tell a full shelf from a thin one
                   before tapping it. -->
              <USelect
                v-model="sort"
                :items="sortOptions"
                icon="i-lucide-arrow-up-down"
                size="sm"
                class="w-40 shrink-0"
                :aria-label="$t('shopMenu.sortLabel')"
              />

              <div
                v-if="categories.length"
                class="flex min-w-0 gap-2 overflow-x-auto pb-0.5"
              >
                <UButton
                  size="xs"
                  class="shrink-0 rounded-full"
                  :color="category ? 'neutral' : 'primary'"
                  :variant="category ? 'outline' : 'solid'"
                  @click="category = ''"
                >
                  {{ $t('shopMenu.allItems') }}
                  <span class="tabular-nums opacity-60">{{ shop.products.length }}</span>
                </UButton>
                <UButton
                  v-for="shelf in categories"
                  :key="shelf.name"
                  size="xs"
                  class="shrink-0 rounded-full"
                  :color="category === shelf.name ? 'primary' : 'neutral'"
                  :variant="category === shelf.name ? 'solid' : 'outline'"
                  @click="category = shelf.name"
                >
                  {{ shelf.name }}
                  <span class="tabular-nums opacity-60">{{ shelf.count }}</span>
                </UButton>
              </div>
            </div>
          </div>

          <p
            v-if="!shop.products.length"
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
                <div
                  v-for="product in group.products"
                  :key="product.id"
                  class="flex items-start gap-3 border-b border-default p-4 transition-colors last:border-b-0 hover:bg-elevated/40"
                >
                  <RemoteImage
                    v-if="showProductImages"
                    :src="product.image_url"
                    :name="product.name"
                    :seed="product.id"
                    :alt="product.name"
                    fallback="blank"
                    class="size-12 shrink-0 rounded-xl"
                  />

                  <div class="min-w-0 flex-1">
                    <div class="mb-1">
                      <p
                        class="text-sm font-medium break-words"
                        :class="product.sold_out ? 'text-muted line-through' : ''"
                      >
                        {{ product.name }}
                        <span
                          v-if="product.sold_out"
                          class="ms-1 text-xs font-normal text-error"
                        >
                          {{ $t('common.soldOut') }}
                        </span>
                      </p>
                      <p
                        v-if="product.details"
                        class="text-xs text-muted break-words"
                        :class="product.sold_out ? 'line-through' : ''"
                      >
                        {{ product.details }}
                      </p>
                    </div>

                    <ul class="flex flex-col divide-y divide-default">
                      <li
                        v-for="variant in product.variants"
                        :key="variant.id"
                        class="flex min-w-0 items-center justify-between gap-3 py-2"
                      >
                        <div class="min-w-0">
                          <p
                            class="text-sm break-words"
                            :class="product.sold_out ? 'text-muted line-through' : ''"
                          >
                            {{ variantLabel(product, variant) }}
                          </p>
                          <p
                            class="text-xs text-muted tabular-nums"
                            :class="product.sold_out ? 'line-through' : ''"
                          >
                            {{ priceInCurrency(variant.resolved_price_lamports, currency) }}
                          </p>
                        </div>

                        <div class="flex shrink-0 items-center gap-1">
                          <UButton
                            icon="i-lucide-minus"
                            color="neutral"
                            variant="outline"
                            size="xs"
                            square
                            :disabled="product.sold_out || quantityOf(variant.id) === 0"
                            :aria-label="$t('productPicker.decreaseAria', { name: variantLabel(product, variant) })"
                            @click="change(variant.id, -1)"
                          />
                          <span
                            class="w-6 text-center text-sm tabular-nums"
                            :class="product.sold_out ? 'text-muted' : ''"
                          >{{ quantityOf(variant.id) }}</span>
                          <UButton
                            icon="i-lucide-plus"
                            color="neutral"
                            variant="outline"
                            size="xs"
                            square
                            :aria-label="$t('productPicker.increaseAria', { name: variantLabel(product, variant) })"
                            :disabled="product.sold_out || (quantityOf(variant.id) === 0 && lines.length >= MAX_LINES)"
                            @click="change(variant.id, 1)"
                          />
                        </div>
                      </li>
                    </ul>
                  </div>
                </div>
              </div>
            </section>
          </div>

          <!-- The basket stays in view below the list, however the list is
               filtered: a search must never hide what is already in it, and
               paying is the one button on it. -->
          <div class="sticky bottom-4 mt-4 rounded-2xl border border-default bg-default p-3 shadow-lg">
            <div class="flex items-baseline justify-between gap-3 text-sm">
              <span class="font-medium">{{ $t('shopMenu.total') }}</span>
              <span class="tabular-nums">{{ priceInCurrency(total, currency) }}</span>
            </div>

            <p
              v-if="lines.length >= MAX_LINES"
              class="mt-1 text-xs text-muted"
            >
              {{ $t('shopMenu.lineLimit', { max: MAX_LINES }) }}
            </p>

            <UAlert
              v-if="payFailure"
              color="error"
              variant="subtle"
              icon="i-lucide-circle-alert"
              :title="$t('shopMenu.payFailureTitle')"
              :description="payFailure"
              class="mt-2"
            />

            <div class="mt-2 flex items-center gap-2">
              <UButton
                :label="$t('shopMenu.pay')"
                icon="i-lucide-qr-code"
                block
                size="lg"
                :loading="creating"
                :disabled="!lines.length || creating"
                @click="pay"
              />
              <UButton
                v-if="lines.length"
                :label="$t('shopMenu.clear')"
                color="neutral"
                variant="ghost"
                @click="clearBasket"
              />
            </div>
          </div>
        </template>
      </div>
    </main>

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
