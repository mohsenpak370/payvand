<script setup lang="ts">
// A picture the seller keeps on a host of their own. It is drawn by each
// reader's browser — this app never opens the link — so the host sees the
// reader and never us, and `no-referrer` keeps where they came from to the
// page they are on. A link that fails, or no link at all, leaves the shop's own
// plate in its place: a menu with a broken image is worse than a monogram.
import { shopInitials, shopTint } from '~/utils/shopBrand'
import { normalizeAccent } from '~/utils/shopTheme'

const props = withDefaults(defineProps<{
  src?: string | null
  alt?: string
  /** What the plate says when there is no picture: the shop's or product's name. */
  name: string
  /** What colours the plate — the shop's id, or a product's. */
  seed: string
  /**
   * What stands in when there is no picture: the shop's plate, or a blank
   * framed box for a product on a menu that has pictures elsewhere.
   */
  fallback?: 'plate' | 'blank'
  /** A chosen shop accent: paints the plate in it instead of the derived tint. */
  accent?: string
}>(), { src: '', alt: '', fallback: 'plate', accent: '' })

/** The seller's accent paints the monogram, when it is a valid colour. */
const accentStyle = computed(() => {
  const accent = normalizeAccent(props.accent)
  return accent
    ? { backgroundImage: `linear-gradient(135deg, ${accent}, color-mix(in oklab, ${accent} 55%, black))` }
    : undefined
})

const failed = ref(false)

/** A new address gets a new chance: a link that was fixed is tried again. */
watch(() => props.src, () => {
  failed.value = false
})

const url = computed(() => (props.src ?? '').trim())
const showImage = computed(() => !!url.value && !failed.value)

function fail() {
  failed.value = true
}
</script>

<template>
  <div class="relative overflow-hidden bg-elevated">
    <img
      v-if="showImage"
      :src="url"
      :alt="props.alt"
      loading="lazy"
      decoding="async"
      referrerpolicy="no-referrer"
      class="size-full object-cover"
      @error="fail"
    >
    <div
      v-else-if="props.fallback === 'blank'"
      class="flex size-full items-center justify-center bg-elevated text-muted"
      aria-hidden="true"
    >
      <UIcon
        name="i-lucide-image"
        class="size-4"
      />
    </div>
    <div
      v-else
      class="flex size-full items-center justify-center bg-gradient-to-br text-sm font-semibold tracking-wide text-white"
      :class="accentStyle ? '' : shopTint(props.seed)"
      :style="accentStyle"
      aria-hidden="true"
    >
      {{ shopInitials(props.name) }}
    </div>
  </div>
</template>
