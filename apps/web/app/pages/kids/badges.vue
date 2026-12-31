<script setup lang="ts">
import { KIDS_BADGES, kidsEarnedBadges } from '~/utils/kidsProgress'

const { progress } = useKidsMode()
const { badgeLook } = useKidsLessons()
const earned = computed(() => new Set(kidsEarnedBadges(progress.value)))
</script>

<template>
  <div class="flex flex-col gap-6">
    <h1 class="text-3xl font-bold">
      {{ $t('kids.badges.title') }}
    </h1>
    <KidsLevel />
    <p class="font-semibold">
      {{ $t('kids.badges.count', { count: earned.size, total: KIDS_BADGES.length }) }}
    </p>
    <ul class="grid grid-cols-2 gap-4 sm:grid-cols-4">
      <li
        v-for="badge in KIDS_BADGES"
        :key="badge"
        class="flex flex-col items-center gap-2 text-center"
      >
        <KidsBadge
          :emoji="badgeLook(badge).emoji"
          :earned="earned.has(badge)"
        />
        <span
          class="text-sm font-medium"
          :class="{ 'text-muted': !earned.has(badge) }"
        >{{ badgeLook(badge).title }}</span>
        <span
          v-if="!earned.has(badge)"
          class="text-muted text-xs"
        >{{ $t('kids.badges.locked') }}</span>
      </li>
    </ul>
  </div>
</template>
