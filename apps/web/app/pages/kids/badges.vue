<script setup lang="ts">
import { KIDS_BADGES, kidsEarnedBadges } from '~/utils/kidsProgress'

const { progress } = useKidsMode()
const { badgeLook } = useKidsLessons()
const earned = computed(() => new Set(kidsEarnedBadges(progress.value)))
const selected = ref<string | null>(null)
const selectedLook = computed(() => selected.value ? badgeLook(selected.value) : null)

const badgeOpen = computed({
  get: () => selected.value !== null,
  set: (open: boolean) => {
    if (!open) selected.value = null
  }
})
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
    <p
      v-if="earned.size"
      class="text-muted text-sm"
    >
      {{ $t('kids.share.tapBadge') }}
    </p>
    <ul class="grid grid-cols-2 gap-4 sm:grid-cols-4">
      <li
        v-for="badge in KIDS_BADGES"
        :key="badge"
        class="flex flex-col items-center gap-2 text-center"
      >
        <button
          v-if="earned.has(badge)"
          type="button"
          class="focus-visible:outline-3 outline-primary/25 flex flex-col items-center gap-2 rounded-xl p-2"
          :aria-label="$t('kids.share.openBadge', { badge: badgeLook(badge).title })"
          @click="selected = badge"
        >
          <KidsBadge
            :emoji="badgeLook(badge).emoji"
            earned
          />
          <span class="text-sm font-medium">{{ badgeLook(badge).title }}</span>
        </button>
        <template v-else>
          <KidsBadge
            :emoji="badgeLook(badge).emoji"
            :earned="false"
          />
          <span class="text-muted text-sm font-medium">{{ badgeLook(badge).title }}</span>
          <span class="text-muted text-xs">{{ $t('kids.badges.locked') }}</span>
        </template>
      </li>
    </ul>

    <UModal
      v-model:open="badgeOpen"
      :title="selectedLook?.title ?? ''"
    >
      <template #body>
        <div
          v-if="selectedLook"
          class="flex flex-col items-center gap-4 text-center"
        >
          <span
            aria-hidden="true"
            class="border-primary bg-primary/10 flex size-36 items-center justify-center rounded-full border-4 text-7xl"
          >{{ selectedLook.emoji }}</span>
          <p class="text-xl font-bold">
            {{ selectedLook.title }}
          </p>
        </div>
      </template>
      <template #footer>
        <div
          v-if="selectedLook"
          class="flex w-full flex-wrap items-center justify-end gap-2"
        >
          <KidsShareButton
            :title="selectedLook.title"
            :text="$t('kids.share.badgeMessage', { badge: selectedLook.title })"
            :label="$t('kids.share.share')"
          />
          <UButton
            color="neutral"
            variant="ghost"
            :label="$t('common.close')"
            @click="badgeOpen = false"
          />
        </div>
      </template>
    </UModal>
  </div>
</template>
