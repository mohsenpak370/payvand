<script setup lang="ts">
// One product on a shop's menu: its picture, name and details, and a counter
// per variant. A sold-out product stays on the menu, struck through, with its
// counters off. In the list layout it is a row; in the grid layout it is a
// card with its picture on top.
import type { SupportedCurrency } from '~/composables/usePaymentApi'
import type { Product, ShopLayout } from '~/composables/useShop'
import { priceInCurrency, variantLabel } from '~/composables/useShop'

const props = withDefaults(defineProps<{
  product: Product
  currency: SupportedCurrency
  /** Whether this menu shows pictures at all (see `useShopMenuBrowse`). */
  showImage: boolean
  /** How many of each variant the buyer picked, keyed by variant id. */
  quantities: Record<string, number>
  /** Whether the basket has no room for another line. */
  basketFull: boolean
  /** The seller's chosen menu arrangement; rows when absent. */
  layout?: ShopLayout
}>(), { layout: 'list' })

const emit = defineEmits<{
  change: [variantId: string, delta: number]
  /** The buyer asked to see the product's picture full size. */
  zoom: [product: Product]
}>()

const hasImage = computed(() => !!props.product.image_url?.trim())
const isGrid = computed(() => props.layout === 'grid')

/** A small square riding beside a row, or a wide plate on top of a card. */
const imageBoxClass = computed(() =>
  isGrid.value ? 'aspect-[4/3] w-full rounded-xl' : 'size-12 shrink-0 rounded-xl'
)

function quantityOf(variantId: string): number {
  return props.quantities[variantId] ?? 0
}
</script>

<template>
  <div
    :class="isGrid
      ? 'flex h-full flex-col gap-3 rounded-2xl border border-default bg-default p-4 transition-colors hover:border-primary/50'
      : 'flex items-start gap-3 border-b border-default p-4 transition-colors last:border-b-0 hover:bg-elevated/40'"
  >
    <template v-if="showImage">
      <button
        v-if="hasImage"
        type="button"
        class="group relative block cursor-zoom-in overflow-hidden focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
        :class="imageBoxClass"
        :aria-label="$t('shopMenu.viewImage', { name: product.name })"
        @click="emit('zoom', product)"
      >
        <RemoteImage
          :src="product.image_url"
          :name="product.name"
          :seed="product.id"
          :alt="product.name"
          fallback="blank"
          class="size-full transition-transform duration-200 group-hover:scale-105"
        />
      </button>
      <RemoteImage
        v-else
        :src="product.image_url"
        :name="product.name"
        :seed="product.id"
        :alt="product.name"
        fallback="blank"
        :class="imageBoxClass"
      />
    </template>

    <div
      class="min-w-0 flex-1"
      :class="isGrid ? 'flex flex-col' : ''"
    >
      <div class="mb-1">
        <p
          class="text-sm font-medium break-words"
          :class="product.sold_out ? 'text-muted line-through' : ''"
        >
          {{ product.name }}
          <!-- inline-block: a parent's line-through does not reach it. -->
          <span
            v-if="product.sold_out"
            class="ms-1 inline-block text-xs font-normal text-error"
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
        <p
          v-if="(product.rating_count ?? 0) > 0"
          class="mt-0.5 flex items-center gap-1 text-xs text-muted tabular-nums"
        >
          <UIcon
            name="i-lucide-star"
            class="size-3 shrink-0 fill-current text-warning"
          />
          {{ $t('shopRating.summary', { average: (product.rating_average ?? 0).toFixed(1), count: product.rating_count ?? 0 }, product.rating_count ?? 0) }}
        </p>
      </div>

      <ul class="flex flex-col divide-y divide-default">
        <li
          v-for="variant in product.variants"
          :key="variant.id"
          class="flex min-w-0 items-center justify-between gap-3 py-2"
        >
          <div class="min-w-0">
            <!-- The product's name heads the card. A single option is the
                 product itself, so only its price shows; with two or more
                 options each row names its choice. -->
            <p
              v-if="product.variants.length > 1"
              class="text-sm break-words"
              :class="product.sold_out ? 'text-muted line-through' : ''"
            >
              {{ variant.name }}
            </p>
            <p
              class="tabular-nums"
              :class="[
                product.variants.length > 1 ? 'text-xs text-muted' : 'text-sm',
                product.sold_out ? 'line-through' : ''
              ]"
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
              @click="emit('change', variant.id, -1)"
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
              :disabled="product.sold_out || (quantityOf(variant.id) === 0 && basketFull)"
              @click="emit('change', variant.id, 1)"
            />
          </div>
        </li>
      </ul>
    </div>
  </div>
</template>
