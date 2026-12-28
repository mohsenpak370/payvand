<script setup lang="ts">
import type { CartLine, Product, ProductVariant, ShopWithProducts } from '~/composables/useShop'
import { menuGroups, priceInCurrency, variantLabel } from '~/composables/useShop'
import { MAX_SEARCH_LENGTH } from '~/utils/inputLimits'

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

interface PickerGroup {
  key: string
  label: string
  currency: ShopWithProducts['currency']
  options: { product: Product, variant: ProductVariant }[]
}

/**
 * Every option in menu order, grouped by shop and category. Below the tree
 * threshold the headings are plain, as a short menu reads faster flat.
 */
const groups = computed<PickerGroup[]>(() =>
  shelves.value.flatMap(shop =>
    menuGroups(shop.products).map(group => ({
      key: `${shop.id}:${group.category}`,
      label: shelves.value.length > 1 && group.category
        ? `${shop.name} · ${group.category}`
        : group.category || shop.name,
      currency: shop.currency,
      options: group.products.flatMap(product =>
        product.variants.map(variant => ({ product, variant }))
      )
    }))
  )
)

/** Each variant is a choice of its own, so it counts toward the threshold. */
const optionCount = computed(() =>
  groups.value.reduce((total, group) => total + group.options.length, 0)
)
const TREE_THRESHOLD = 5
const treeView = computed(() => optionCount.value > TREE_THRESHOLD)

/** Search and category folding are only shown when the menu is long enough. */
const query = ref('')
const searching = computed(() => query.value.trim().length > 0)
const expandedGroups = ref<string[]>([])
const isGroupOpen = (key: string) => expandedGroups.value.includes(key)
function toggleGroup(key: string) {
  expandedGroups.value = isGroupOpen(key)
    ? expandedGroups.value.filter(item => item !== key)
    : [...expandedGroups.value, key]
}

const visibleGroups = computed(() => {
  const needle = query.value.trim().toLowerCase()
  if (!needle) return groups.value
  return groups.value
    .map((group) => {
      const groupMatches = group.label.toLowerCase().includes(needle)
      const options = groupMatches
        ? group.options
        : group.options.filter(({ product, variant }) => [
            product.name,
            product.details,
            product.category,
            variant.name,
            variantLabel(product, variant)
          ].some(text => text.toLowerCase().includes(needle)))
      return { ...group, options }
    })
    .filter(group => group.options.length > 0)
})

/** Every variant of every product, for keeping the cart in menu order. */
const allOptions = computed(() => groups.value.flatMap(group => group.options))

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

    <UInput
      v-if="treeView"
      v-model="query"
      :maxlength="MAX_SEARCH_LENGTH"
      type="search"
      icon="i-lucide-search"
      size="sm"
      enterkeyhint="search"
      class="min-w-0 flex-1"
      :placeholder="$t('productPicker.searchPlaceholder')"
      :aria-label="$t('productPicker.searchPlaceholder')"
    >
      <template
        v-if="query"
        #trailing
      >
        <UButton
          icon="i-lucide-x"
          color="neutral"
          variant="ghost"
          size="xs"
          square
          :aria-label="$t('productPicker.clearSearch')"
          :title="$t('productPicker.clearSearch')"
          @click="query = ''"
        />
      </template>
    </UInput>

    <p
      v-if="treeView && searching && !visibleGroups.length"
      class="py-2 text-center text-sm text-muted"
    >
      {{ $t('productPicker.noResults') }}
    </p>

    <ul
      v-if="!treeView || visibleGroups.length"
      class="flex flex-col divide-y divide-default"
    >
      <template
        v-for="group in treeView ? visibleGroups : groups"
        :key="group.key"
      >
        <li class="pt-2 pb-1">
          <button
            v-if="treeView && !searching"
            type="button"
            class="flex w-full items-center gap-1.5 text-start text-xs font-medium tracking-wide text-muted uppercase transition-colors hover:text-default"
            :aria-expanded="isGroupOpen(group.key)"
            @click="toggleGroup(group.key)"
          >
            <UIcon
              name="i-lucide-chevron-right"
              class="size-3.5 shrink-0 transition-transform"
              :class="isGroupOpen(group.key) ? 'rotate-90' : ''"
              aria-hidden="true"
            />
            <UIcon
              name="i-lucide-folder"
              class="size-3.5 shrink-0"
              aria-hidden="true"
            />
            {{ group.label }}
            <span class="font-normal normal-case tabular-nums">· {{ group.options.length }}</span>
          </button>
          <span
            v-else
            class="flex items-center gap-1.5 text-xs font-medium text-muted"
            :class="treeView ? 'tracking-wide uppercase' : ''"
          >
            <UIcon
              v-if="treeView"
              name="i-lucide-folder"
              class="size-3.5 shrink-0"
              aria-hidden="true"
            />
            {{ group.label }}
            <span
              v-if="treeView"
              class="font-normal normal-case tabular-nums"
            >· {{ group.options.length }}</span>
          </span>
        </li>
        <template v-if="!treeView || searching || isGroupOpen(group.key)">
          <!-- One row per option: a size or a colour is a choice the seller
               makes for the customer, at that option's own price. -->
          <li
            v-for="option in group.options"
            :key="`${option.product.id}:${option.variant.id}`"
            class="flex min-w-0 items-center justify-between gap-3 py-2"
          >
            <div class="min-w-0">
              <p
                class="text-sm break-words"
                :class="option.product.sold_out ? 'text-muted line-through' : ''"
              >
                {{ variantLabel(option.product, option.variant) }}
                <span
                  v-if="option.product.sold_out"
                  class="ms-1 inline-block text-xs font-normal text-error"
                >
                  {{ $t('common.soldOut') }}
                </span>
              </p>
              <p
                class="text-xs text-muted tabular-nums"
                :class="option.product.sold_out ? 'line-through' : ''"
              >
                {{ priceInCurrency(option.variant.resolved_price_lamports, group.currency) }}
              </p>
              <p
                v-if="(option.product.rating_count ?? 0) > 0"
                class="mt-0.5 flex items-center gap-1 text-xs text-muted tabular-nums"
              >
                <UIcon
                  name="i-lucide-star"
                  class="size-3 shrink-0 fill-current text-warning"
                />
                {{ $t('shopRating.summary', { average: (option.product.rating_average ?? 0).toFixed(1), count: option.product.rating_count ?? 0 }, option.product.rating_count ?? 0) }}
              </p>
            </div>

            <div class="flex shrink-0 items-center gap-1">
              <UButton
                icon="i-lucide-minus"
                color="neutral"
                variant="outline"
                size="xs"
                square
                :disabled="quantityFor(option.product, option.variant) === 0"
                :aria-label="$t('productPicker.decreaseAria', { name: variantLabel(option.product, option.variant) })"
                @click="decrease(option.product, option.variant)"
              />
              <span class="w-6 text-center text-sm tabular-nums">{{ quantityFor(option.product, option.variant) }}</span>
              <UButton
                icon="i-lucide-plus"
                color="neutral"
                variant="outline"
                size="xs"
                square
                :aria-label="$t('productPicker.increaseAria', { name: variantLabel(option.product, option.variant) })"
                :disabled="option.product.sold_out || (quantityFor(option.product, option.variant) === 0 && atLineLimit)"
                @click="increase(option.product, option.variant)"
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
