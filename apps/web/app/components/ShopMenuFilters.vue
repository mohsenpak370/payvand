<script setup lang="ts">
// Finding one item on a long menu is the buyer's first task, so the search,
// the shelves and the order stay above the list, and narrow or rearrange it as
// they are used.
import type { ProductSort } from '~/composables/useShop'

defineProps<{
  /** The shelves this shop uses, with how many products each holds. */
  categories: { name: string, count: number }[]
  /** How many products the whole menu holds, for the "All" shelf. */
  productCount: number
}>()

const query = defineModel<string>('query', { required: true })
const category = defineModel<string>('category', { required: true })
const sort = defineModel<ProductSort>('sort', { required: true })

const { t } = useI18n()

const sortOptions = computed<{ label: string, value: ProductSort }[]>(() => [
  { label: t('shopMenu.sortMenu'), value: 'menu' },
  { label: t('shopMenu.sortPriceAsc'), value: 'price-asc' },
  { label: t('shopMenu.sortPriceDesc'), value: 'price-desc' },
  { label: t('shopMenu.sortName'), value: 'name' }
])
</script>

<template>
  <div class="sticky top-2 z-10 mb-4 flex flex-col gap-2 rounded-2xl bg-default/90 p-2 backdrop-blur">
    <UInput
      v-model="query"
      icon="i-lucide-search"
      size="lg"
      class="w-full"
      :placeholder="$t('shopMenu.searchPlaceholder')"
    />

    <div class="flex items-center gap-2">
      <USelect
        v-model="sort"
        :items="sortOptions"
        icon="i-lucide-arrow-up-down"
        size="sm"
        class="w-40 shrink-0"
        :aria-label="$t('shopMenu.sortLabel')"
      />

      <!-- A shelf is a choice, and each carries how many products it
           holds, so the buyer can tell a full shelf from a thin one
           before tapping it. -->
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
          <span class="tabular-nums opacity-60">{{ productCount }}</span>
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
</template>
