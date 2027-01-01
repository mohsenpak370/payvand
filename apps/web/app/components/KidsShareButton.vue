<script setup lang="ts">
import { onBeforeUnmount, ref } from 'vue'
import { kidsHomePath } from '#shared/kids'

/** Shares a text and the Payvand Kids link with the device's share sheet, or copies them. */
const props = defineProps<{
  title: string
  text: string
  label: string
  block?: boolean
}>()

const state = ref<'' | 'copied' | 'failed'>('')
let reset: ReturnType<typeof setTimeout> | undefined

function shareUrl() {
  return typeof window === 'undefined' ? kidsHomePath() : `${window.location.origin}${kidsHomePath()}`
}

async function share() {
  const url = shareUrl()
  state.value = ''
  clearTimeout(reset)
  try {
    if (typeof navigator !== 'undefined' && typeof navigator.share === 'function') {
      await navigator.share({ title: props.title, text: props.text, url })
      return
    }
  } catch (error) {
    if (error instanceof DOMException && error.name === 'AbortError') return
  }
  try {
    await navigator.clipboard.writeText(`${props.text} ${url}`)
    state.value = 'copied'
  } catch {
    state.value = 'failed'
  }
  reset = setTimeout(() => {
    state.value = ''
  }, 2_500)
}

onBeforeUnmount(() => clearTimeout(reset))
</script>

<template>
  <div class="flex flex-col items-center gap-1">
    <UButton
      icon="i-lucide-share-2"
      :block="block"
      :label="label"
      @click="share"
    />
    <span
      v-if="state === 'copied'"
      class="text-success text-xs"
      aria-live="polite"
    >{{ $t('kids.share.copied') }}</span>
    <span
      v-else-if="state === 'failed'"
      class="text-error text-xs"
      aria-live="polite"
    >{{ $t('kids.share.failed') }}</span>
  </div>
</template>
