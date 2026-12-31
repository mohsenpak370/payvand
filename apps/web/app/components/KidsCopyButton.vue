<script setup lang="ts">
import { onBeforeUnmount, ref } from 'vue'

/** A big button that copies `value` and says so for a moment. */
const props = defineProps<{ value: string, label: string }>()

const copied = ref(false)
let reset: ReturnType<typeof setTimeout> | undefined

async function copy() {
  try {
    await navigator.clipboard.writeText(props.value)
  } catch {
    // A refused clipboard still leaves the address or the code on the screen.
    return
  }
  copied.value = true
  clearTimeout(reset)
  reset = setTimeout(() => {
    copied.value = false
  }, 2_000)
}

onBeforeUnmount(() => clearTimeout(reset))
</script>

<template>
  <UButton
    size="xl"
    block
    :icon="copied ? 'i-lucide-check' : 'i-lucide-copy'"
    :label="copied ? $t('kids.faucet.copied') : label"
    @click="copy"
  />
</template>
