<script setup lang="ts">
// The top of a shop's menu: its picture, name, description, and what its
// prices are in. The seller's chosen theme decides whether it is the plain
// bordered card, a soft wash, or a filled accent banner.
import type { SupportedCurrency } from '~/composables/usePaymentApi'
import type { ShopPattern, ShopTheme, ShopWithProducts } from '~/composables/useShop'
import { shopTint } from '~/utils/shopBrand'
import { shopPatternClass } from '~/utils/shopTheme'

const props = withDefaults(defineProps<{
  shop: ShopWithProducts
  currency: SupportedCurrency
  /** The surface style chosen in the editor; classic when absent. */
  theme?: ShopTheme
  /** The seller's accent colour, used by the monogram and bold banner. */
  accent?: string
  /** The header-card pattern chosen for the kind of shop; plain when absent. */
  pattern?: ShopPattern
}>(), { theme: 'classic', accent: '', pattern: 'none' })

/** The shop's tint, from its id: the same on every visit, and no field. */
const tint = computed(() => shopTint(props.shop.id))

/** The chosen header pattern's classes, or empty for plain. */
const patternClass = computed(() => shopPatternClass(props.pattern, props.theme))

/** The bold theme fills the banner with the page's accent colour. */
const headerStyle = computed(() => props.theme === 'bold'
  ? {
      borderColor: 'transparent',
      background: 'linear-gradient(135deg, var(--shop-accent), color-mix(in oklab, var(--shop-accent) 62%, black))',
      color: '#fff'
    }
  : undefined)
</script>

<template>
  <header
    class="relative mb-5 overflow-hidden rounded-2xl border border-default p-5 sm:p-6"
    :style="headerStyle"
  >
    <!-- The chosen pattern sits behind the header's words, drawn in the
         accent colour; bold uses white ink so it stays visible on the fill. -->
    <div
      v-if="patternClass"
      :class="patternClass"
      aria-hidden="true"
    />
    <!-- The shop's tint bled into a corner, so the header reads as a
         brand without needing a logo the shop never uploaded. The bold theme
         fills the whole banner with the accent, so it gets a white glow. -->
    <div
      v-if="theme === 'bold'"
      class="pointer-events-none absolute -end-10 -top-12 size-40 rounded-full bg-white/15 blur-2xl"
      aria-hidden="true"
    />
    <div
      v-else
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
        :accent="accent"
        class="size-14 shrink-0 rounded-2xl shadow-sm sm:size-16"
      />

      <div class="min-w-0 flex-1">
        <h1
          class="text-2xl leading-tight font-semibold tracking-tight break-words sm:text-3xl"
          :class="theme === 'bold' ? 'text-white' : ''"
        >
          {{ shop.name }}
        </h1>
        <p
          v-if="shop.description"
          class="mt-1 text-sm break-words"
          :class="theme === 'bold' ? 'text-white/80' : 'text-muted'"
        >
          {{ shop.description }}
        </p>
        <div class="mt-3 flex flex-wrap items-center gap-2">
          <UBadge
            color="neutral"
            variant="subtle"
            size="sm"
            :class="theme === 'bold' ? 'bg-white/15 text-white' : ''"
          >
            {{ $t('shopMenu.pricesIn', { currency: currency.toUpperCase() }) }}
          </UBadge>
          <UBadge
            v-if="shop.products.length"
            color="neutral"
            variant="subtle"
            size="sm"
            :class="theme === 'bold' ? 'bg-white/15 text-white' : ''"
          >
            {{ $t('shopMenu.items', { count: shop.products.length }) }}
          </UBadge>
          <UBadge
            v-if="(shop.rating_count ?? 0) > 0"
            color="neutral"
            variant="subtle"
            size="sm"
            :class="theme === 'bold' ? 'bg-white/15 text-white' : ''"
          >
            <UIcon
              name="i-lucide-star"
              class="size-3 fill-current text-warning"
            />
            {{ $t('shopRating.summary', { average: (shop.rating_average ?? 0).toFixed(1), count: shop.rating_count ?? 0 }, shop.rating_count ?? 0) }}
          </UBadge>
        </div>
      </div>
    </div>
  </header>
</template>
