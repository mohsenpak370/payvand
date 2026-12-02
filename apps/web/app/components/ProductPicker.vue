<script setup lang="ts">
import type { CartLine, Product, ProductVariant, ShopWithProducts } from '~/composables/useShop'
import { menuGroups, priceInCurrency, variantLabel } from '~/composables/useShop'

// Tapping products is the whole point: a seller behind a counter should price a
// payment by quantity, not by adding up numbers in their head. The total here
// is what the invoice charges, and each line becomes the buyer's receipt.
//
// A product sold in sizes or colours is one choice per variant, each at the
// price it charges: the seller picks what the customer actually asked for.
const props = defineProps<{ shops: ShopWithProducts[] }>()
const lines = defineModel<CartLine[]>({ required: true })

/** Shops with something to sell, in the order the profile lists them. */
const shelves = computed(() => props.shops.filter(shop => shop.products.length > 0))
/** Every variant of every product, for keeping the cart in menu order. */
const allOptions = computed(() =>
  shelves.value.flatMap(shop =>
    shop.products.flatMap(product =>
      product.variants.map(variant => ({ product, variant }))
    )
  )
)

// Mirrors `MAX_ITEMS` in the API: every line ends up inside the QR code, so a
// receipt that added one more would stop being scannable.
const MAX_LINES = 8
const atLineLimit = computed(() => lines.value.length >= MAX_LINES)

const { currency } = useCurrencyPreference()
const rates = useSolRates()

const total = computed(() =>
  lines.value.reduce(
    (sum, line) => sum + line.variant.resolved_price_lamports * line.quantity,
    0
  )
)

/** A shop's menu is written in one currency, and the invoice charges in it. */
const shelfCurrency = computed(() => shelves.value[0]?.currency ?? 'sol')

function sameOption(line: CartLine, product: Product, variant: ProductVariant): boolean {
  return line.product.id === product.id && line.variant.id === variant.id
}

function quantityFor(product: Product, variant: ProductVariant): number {
  return lines.value.find(line => sameOption(line, product, variant))?.quantity ?? 0
}

/**
 * Sets a variant's quantity, keeping the cart in list order so the receipt
 * reads like the menu. Zero removes the line rather than keeping a ghost.
 */
function setQuantity(product: Product, variant: ProductVariant, quantity: number) {
  const next = Math.max(0, Math.min(99, quantity))
  // A sold-out product cannot be added, even from a stale menu, but it can
  // still be taken off a cart that already holds it. The API refuses it too,
  // so a request from a page that was already open charges nothing.
  if (product.sold_out && next > quantityFor(product, variant)) return
  const without = lines.value.filter(line => !sameOption(line, product, variant))
  if (next === 0) {
    lines.value = without
    return
  }
  const ordered = allOptions.value
    .map(item => (item.product.id === product.id && item.variant.id === variant.id
      ? { product, variant, quantity: next }
      : without.find(line => line.product.id === item.product.id && line.variant.id === item.variant.id)))
    .filter((line): line is CartLine => Boolean(line))
  lines.value = ordered
}

function increase(product: Product, variant: ProductVariant) {
  setQuantity(product, variant, quantityFor(product, variant) + 1)
}

function decrease(product: Product, variant: ProductVariant) {
  setQuantity(product, variant, quantityFor(product, variant) - 1)
}

function clear() {
  lines.value = []
}

const fiatTotal = computed(() => {
  const value = fiatValueOf(shelfCurrency.value, total.value, rates.value, currency.value)
  return value === null ? null : formatFiat(value, currency.value)
})
</script>

<template>
  <div class="flex flex-col gap-3 rounded-xl border border-default p-3">
    <div class="flex items-center justify-between gap-3">
      <span class="text-sm font-medium">{{ $t('productPicker.fromYourShops') }}</span>
      <UButton
        v-if="lines.length"
        :label="$t('productPicker.clear')"
        color="neutral"
        variant="ghost"
        size="xs"
        @click="clear"
      />
    </div>

    <ul
      v-for="shop in shelves"
      :key="shop.id"
      class="flex flex-col divide-y divide-default"
    >
      <template
        v-for="group in menuGroups(shop.products)"
        :key="`${shop.id}:${group.category}`"
      >
        <!-- A category is a heading on the menu; an uncategorised product
             keeps its place under the shop's own name. -->
        <li class="pt-2 pb-1 text-xs font-medium text-muted">
          {{ group.category || shop.name }}
        </li>
        <template
          v-for="product in group.products"
          :key="product.id"
        >
          <!-- One row per variant: a size or a colour is a choice the seller
               makes for the customer, at that variant's own price. -->
          <li
            v-for="variant in product.variants"
            :key="`${product.id}:${variant.id}`"
            class="flex min-w-0 items-center justify-between gap-3 py-2"
          >
            <div class="min-w-0">
              <p
                class="text-sm break-words"
                :class="product.sold_out ? 'text-muted line-through' : ''"
              >
                {{ variantLabel(product, variant) }}
                <span
                  v-if="product.sold_out"
                  class="ms-1 text-xs font-normal text-error"
                >
                  {{ $t('common.soldOut') }}
                </span>
              </p>
              <p
                class="text-xs text-muted tabular-nums"
                :class="product.sold_out ? 'line-through' : ''"
              >
                {{ priceInCurrency(variant.resolved_price_lamports, shop.currency) }}
              </p>
            </div>

            <div class="flex shrink-0 items-center gap-1">
              <UButton
                icon="i-lucide-minus"
                color="neutral"
                variant="outline"
                size="xs"
                square
                :disabled="product.sold_out || quantityFor(product, variant) === 0"
                :aria-label="$t('productPicker.decreaseAria', { name: variantLabel(product, variant) })"
                @click="decrease(product, variant)"
              />
              <span class="w-6 text-center text-sm tabular-nums">{{ quantityFor(product, variant) }}</span>
              <UButton
                icon="i-lucide-plus"
                color="neutral"
                variant="outline"
                size="xs"
                square
                :aria-label="$t('productPicker.increaseAria', { name: variantLabel(product, variant) })"
                :disabled="product.sold_out || (quantityFor(product, variant) === 0 && atLineLimit)"
                @click="increase(product, variant)"
              />
            </div>
          </li>
        </template>
      </template>
    </ul>

    <div class="flex items-baseline justify-between gap-3 border-t border-default pt-2 text-sm">
      <span class="font-medium">{{ $t('productPicker.total') }}</span>
      <span class="tabular-nums">
        {{ priceInCurrency(total, shelfCurrency) }}
        <span
          v-if="fiatTotal"
          class="text-muted"
        >(≈ {{ fiatTotal }})</span>
      </span>
    </div>

    <p
      v-if="atLineLimit"
      class="text-xs text-muted"
    >
      {{ $t('productPicker.limit', { max: MAX_LINES }) }}
    </p>
  </div>
</template>
