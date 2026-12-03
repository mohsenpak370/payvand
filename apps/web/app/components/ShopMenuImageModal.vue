<script setup lang="ts">
// A product's picture, full size. The menu's thumbnail is a crop at 48px, too
// small to see what is being bought; this shows the whole picture, uncropped,
// with the product's name and details. Open while `product` is set; closing
// clears it.
import type { Product } from '~/composables/useShop'

const product = defineModel<Product | null>('product', { required: true })

const failed = ref(false)

/** Each picture gets its own chance to load. */
watch(product, () => {
  failed.value = false
})

const open = computed({
  get: () => product.value !== null,
  set: (value: boolean) => {
    if (!value) product.value = null
  }
})
</script>

<template>
  <UModal
    v-model:open="open"
    :title="product?.name ?? ''"
    :description="product?.details || undefined"
    :ui="{ content: 'sm:max-w-2xl' }"
  >
    <template #body>
      <div
        v-if="product"
        class="flex items-center justify-center overflow-hidden rounded-xl bg-elevated"
      >
        <img
          v-if="!failed"
          :src="product.image_url"
          :alt="product.name"
          decoding="async"
          referrerpolicy="no-referrer"
          class="max-h-[70svh] w-auto max-w-full object-contain"
          @error="failed = true"
        >
        <div
          v-else
          class="flex flex-col items-center gap-2 px-6 py-16 text-center text-sm text-muted"
        >
          <UIcon
            name="i-lucide-image-off"
            class="size-6"
          />
          {{ $t('shopMenu.imageFailed') }}
        </div>
      </div>
    </template>
  </UModal>
</template>
