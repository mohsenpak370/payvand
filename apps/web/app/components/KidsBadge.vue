<script setup lang="ts">
/** A badge's picture. A picture and nothing more: kid badges are never NFTs. */
defineProps<{ emoji: string, earned: boolean }>()
</script>

<template>
  <span
    aria-hidden="true"
    class="relative flex size-16 shrink-0 items-center justify-center overflow-hidden rounded-full border-4 text-3xl"
    :class="earned ? 'border-primary bg-primary/10' : 'border-default bg-elevated opacity-50 grayscale'"
  >
    {{ emoji }}
    <!-- The light pass the adult badges get; locked badges stay still. -->
    <span
      v-if="earned"
      data-shine
      class="pointer-events-none absolute inset-0 overflow-hidden rounded-full before:absolute before:inset-0 before:animate-badge-shine before:bg-linear-110 before:from-transparent before:from-30% before:via-white/70 before:to-transparent before:to-70% motion-reduce:hidden"
    />
  </span>
</template>
