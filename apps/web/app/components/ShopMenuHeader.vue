<script setup lang="ts">
// The top of a shop's menu: its picture, name, description, and what its
// prices are in.
import type { SupportedCurrency } from '~/composables/usePaymentApi'
import type { ShopWithProducts } from '~/composables/useShop'
import { shopTint } from '~/utils/shopBrand'

const props = defineProps<{
  shop: ShopWithProducts
  currency: SupportedCurrency
}>()

/** The shop's tint, from its id: the same on every visit, and no field. */
const tint = computed(() => shopTint(props.shop.id))
</script>

<template>
  <header class="relative mb-5 overflow-hidden rounded-2xl border border-default p-5">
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
</template>
