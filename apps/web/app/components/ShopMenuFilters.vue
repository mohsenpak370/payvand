<script setup lang="ts">
// Finding one item on a long menu is the buyer's first task, so the search,
// the shelves and the order stay above the list, and narrow or rearrange it as
// they are used.
import type { ProductSort } from '~/composables/useShop'
import { MAX_SEARCH_LENGTH } from '~/utils/inputLimits'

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

const SORTS: readonly ProductSort[] = ['menu', 'price-asc', 'price-desc', 'name']

/** A native change gives back a string; only a known sort is kept. */
function onSortChange(event: Event) {
  const value = (event.target as HTMLSelectElement | null)?.value
  if (value && (SORTS as readonly string[]).includes(value)) {
    sort.value = value as ProductSort
  }
}
</script>

<template>
  <div class="sticky top-2 z-20 mb-4 flex flex-col gap-2 rounded-2xl border border-default bg-default/95 p-2 shadow-sm backdrop-blur">
    <div class="flex items-center gap-2">
      <UInput
        v-model="query"
        :maxlength="MAX_SEARCH_LENGTH"
        type="search"
        icon="i-lucide-search"
        size="lg"
        enterkeyhint="search"
        class="min-w-0 flex-1"
        :placeholder="$t('shopMenu.searchPlaceholder')"
        :aria-label="$t('shopMenu.searchPlaceholder')"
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
            :aria-label="$t('shopMenu.clearSearch')"
            :title="$t('shopMenu.clearSearch')"
            @click="query = ''"
          />
        </template>
      </UInput>

      <!-- A native select opens the phone's own picker, never clips inside the
           sticky bar, and always shows the selected order in full. -->
      <div class="relative shrink-0">
        <UIcon
          name="i-lucide-arrow-up-down"
          class="pointer-events-none absolute start-2.5 top-1/2 size-4 -translate-y-1/2 text-muted"
          aria-hidden="true"
        />
        <select
          :value="sort"
          class="h-10 appearance-none rounded-lg border border-default bg-default ps-8 pe-8 text-sm font-medium text-default transition-colors hover:border-primary/50 focus:outline-none focus-visible:ring-2 focus-visible:ring-primary"
          :aria-label="$t('shopMenu.sortLabel')"
          @change="onSortChange"
        >
          <option
            v-for="option in sortOptions"
            :key="option.value"
            :value="option.value"
          >
            {{ option.label }}
          </option>
        </select>
        <UIcon
          name="i-lucide-chevron-down"
          class="pointer-events-none absolute end-2.5 top-1/2 size-4 -translate-y-1/2 text-muted"
          aria-hidden="true"
        />
      </div>
    </div>

    <!-- A shelf is a choice, and each carries how many products it holds, so
         the buyer can tell a full shelf from a thin one before tapping it.
         The row is its own line so it gets the full width on a phone. -->
    <div
      v-if="categories.length"
      class="flex min-w-0 gap-1.5 overflow-x-auto pb-0.5"
      role="group"
      :aria-label="$t('shopMenu.categoryLabel')"
    >
      <UButton
        size="sm"
        class="shrink-0 rounded-full"
        :color="category ? 'neutral' : 'primary'"
        :variant="category ? 'outline' : 'solid'"
        :aria-pressed="!category"
        @click="category = ''"
      >
        {{ $t('shopMenu.allItems') }}
        <span class="tabular-nums opacity-70">{{ productCount }}</span>
      </UButton>
      <UButton
        v-for="shelf in categories"
        :key="shelf.name"
        size="sm"
        class="shrink-0 rounded-full"
        :color="category === shelf.name ? 'primary' : 'neutral'"
        :variant="category === shelf.name ? 'solid' : 'outline'"
        :aria-pressed="category === shelf.name"
        @click="category = shelf.name"
      >
        {{ shelf.name }}
        <span class="tabular-nums opacity-70">{{ shelf.count }}</span>
      </UButton>
    </div>
  </div>
</template>
