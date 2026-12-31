<script setup lang="ts">
/** A badge's picture. A picture and nothing more: kid badges are never NFTs. */
defineProps<{ emoji: string, earned: boolean }>()
</script>

<template>
  <span
    aria-hidden="true"
    class="flex size-16 shrink-0 items-center justify-center rounded-full border-4 text-3xl"
    :class="earned ? 'border-primary bg-primary/10' : 'border-default bg-elevated opacity-50 grayscale'"
  >
    {{ emoji }}
  </span>
</template>
