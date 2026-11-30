<script setup lang="ts">
// A shop, as its customers see it: the menu, a basket, and a payment of their
// own. Reached by scanning the code the shop prints, so it asks for no account —
// the buyer picks what they want and pays straight from the shop's page.
//
// Nothing here decides a price. The page sends the variant ids and quantities,
// and the API answers with an invoice priced from the shop's own rows, which is
// then handed to the same checkout every other code uses.
import type { ShopWithProducts } from '~/composables/useShop'
import { menuGroups, priceInCurrency, variantLabel } from '~/composables/useShop'

definePageMeta({ layout: 'blank' })

const { t } = useI18n()
useSeoMeta({ title: t('shopMenu.metaTitle') })

const route = useRoute()
const shopId = computed(() => String(route.params.id ?? ''))

const api = useShopApi()

const shop = ref<ShopWithProducts | null>(null)
const loading = ref(true)
const loadFailure = ref('')

/** How many of each variant the buyer picked, keyed by variant id. */
const quantities = reactive<Record<string, number>>({})

const creating = ref(false)
const payFailure = ref('')
/** The invoice this visit made, once the buyer asked for one. */
const payload = ref('')

const currency = computed(() => shop.value?.currency ?? 'sol')

/** Every variant on the menu, with the product it belongs to. */
const options = computed(() =>
  (shop.value?.products ?? []).flatMap(product =>
    product.variants.map(variant => ({ product, variant }))
  )
)

const lines = computed(() =>
  options.value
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
  // Zero is a value, not an absent key: a line disappears from the basket by
  // being zero, which keeps every write an assignment.
  quantities[variantId] = Math.max(0, Math.min(99, quantityOf(variantId) + delta))
}

function clearBasket() {
  for (const key of Object.keys(quantities)) quantities[key] = 0
}

async function load() {
  loading.value = true
  loadFailure.value = ''
  try {
    shop.value = await api.publicMenu(shopId.value)
  } catch (error) {
    loadFailure.value = apiErrorMessage(error, t('shopMenu.loadFailure'))
  } finally {
    loading.value = false
  }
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
    payload.value = created.qrPayload
    clearBasket()
  } catch (error) {
    payFailure.value = apiErrorMessage(error, t('shopMenu.payFailure'))
  } finally {
    creating.value = false
  }
}

function backToMenu() {
  payload.value = ''
  payFailure.value = ''
  void load()
}

onMounted(load)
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
        <PaymentCheckout :source="payload" />
      </div>

      <div
        v-else
        class="w-full max-w-2xl"
      >
        <p
          v-if="loading"
          class="py-16 text-center text-sm text-muted"
        >
          {{ $t('shopMenu.loading') }}
        </p>

        <div
          v-else-if="loadFailure"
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
          <header class="mb-6 flex flex-col gap-1">
            <h1 class="text-xl font-semibold break-words">
              {{ shop.name }}
            </h1>
            <p
              v-if="shop.description"
              class="text-sm text-muted"
            >
              {{ shop.description }}
            </p>
            <p class="text-xs text-muted">
              {{ $t('shopMenu.pricesIn', { currency: currency.toUpperCase() }) }}
            </p>
          </header>

          <p
            v-if="!shop.products.length"
            class="rounded-xl border border-default p-6 text-center text-sm text-muted"
          >
            {{ $t('shopMenu.emptyMenu') }}
          </p>

          <div
            v-else
            class="flex flex-col gap-6"
          >
            <section
              v-for="group in menuGroups(shop.products)"
              :key="group.category"
              class="flex flex-col gap-2"
            >
              <h2
                v-if="group.category"
                class="text-xs font-medium tracking-wide text-muted uppercase"
              >
                {{ group.category }}
              </h2>

              <div class="overflow-hidden rounded-xl border border-default">
                <div
                  v-for="product in group.products"
                  :key="product.id"
                  class="border-b border-default p-3 last:border-b-0"
                >
                  <div class="mb-1">
                    <p class="text-sm font-medium break-words">
                      {{ product.name }}
                    </p>
                    <p
                      v-if="product.details"
                      class="text-xs text-muted break-words"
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
                        <p class="text-sm break-words">
                          {{ variantLabel(product, variant) }}
                        </p>
                        <p class="text-xs text-muted tabular-nums">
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
                          :disabled="quantityOf(variant.id) === 0"
                          :aria-label="$t('productPicker.decreaseAria', { name: variantLabel(product, variant) })"
                          @click="change(variant.id, -1)"
                        />
                        <span class="w-6 text-center text-sm tabular-nums">{{ quantityOf(variant.id) }}</span>
                        <UButton
                          icon="i-lucide-plus"
                          color="neutral"
                          variant="outline"
                          size="xs"
                          square
                          :aria-label="$t('productPicker.increaseAria', { name: variantLabel(product, variant) })"
                          :disabled="quantityOf(variant.id) === 0 && lines.length >= MAX_LINES"
                          @click="change(variant.id, 1)"
                        />
                      </div>
                    </li>
                  </ul>
                </div>
              </div>
            </section>

            <!-- The basket stays in view, and paying is the one button on it. -->
            <div class="sticky bottom-4 rounded-xl border border-default bg-default p-3 shadow-sm">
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
