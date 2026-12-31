<script setup lang="ts">
defineEmits<{ retry: [] }>()
</script>

<template>
  <div
    role="alert"
    class="flex flex-col gap-3"
  >
    <p class="text-lg font-semibold">
      {{ $t('kids.loadError') }}
    </p>
    <UButton
      size="xl"
      icon="i-lucide-rotate-ccw"
      class="self-start"
      :label="$t('kids.retry')"
      @click="$emit('retry')"
    />
  </div>
</template>
