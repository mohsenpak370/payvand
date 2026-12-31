<script setup lang="ts">
import { computed } from 'vue'
import { useKidsMode } from '~/composables/useKidsMode'

/** The child's level, and how far the next one is. */
const { points, level } = useKidsMode()
const share = computed(() => {
  const { level: now, next } = level.value
  return next ? Math.round((points.value - now.minPoints) / (next.minPoints - now.minPoints) * 100) : 100
})
</script>

<template>
  <UCard>
    <div class="flex flex-col gap-3">
      <div class="flex items-baseline justify-between gap-3">
        <span class="text-xl font-bold">{{ $t(`kids.levels.${level.level.key}`) }}</span>
        <span class="text-muted tabular-nums">{{ $t('kids.points', { points }) }}</span>
      </div>
      <UProgress
        :model-value="share"
        :aria-label="$t(`kids.levels.${level.level.key}`)"
        size="xl"
      />
      <p class="text-muted text-sm">
        {{ level.next
          ? $t('kids.nextLevel', { points: level.next.minPoints - points, level: $t(`kids.levels.${level.next.key}`) })
          : $t('kids.topLevel') }}
      </p>
    </div>
  </UCard>
</template>
