<script setup lang="ts">
import { kidsBadgesPath, kidsLearnPath, kidsLessonPath, kidsPracticePath } from '#shared/kids'
import { kidsEarnedBadges, kidsNextLesson } from '~/utils/kidsProgress'

const { profile, progress } = useKidsMode()
const { lessons, badgeLook } = useKidsLessons()

const next = computed(() => kidsNextLesson(progress.value))
const earned = computed(() => kidsEarnedBadges(progress.value))
</script>

<template>
  <div class="flex flex-col gap-6">
    <h1 class="text-3xl font-bold">
      {{ $t('kids.home.hello', { name: profile?.nickname ?? '' }) }}
    </h1>

    <KidsLevel />

    <UCard>
      <div class="flex flex-col gap-4">
        <template v-if="next">
          <p class="text-muted font-medium">
            {{ $t('kids.home.next') }}
          </p>
          <p class="flex items-center gap-3 text-2xl font-bold">
            <span aria-hidden="true">{{ lessons.get(next)?.emoji }}</span>
            {{ lessons.get(next)?.title }}
          </p>
          <UButton
            :to="kidsLessonPath(next)"
            size="xl"
            block
            icon="i-lucide-play"
            :label="$t('kids.home.continue')"
          />
        </template>
        <template v-else>
          <p class="text-2xl font-bold">
            🎉 {{ $t('kids.home.allDone') }}
          </p>
          <UButton
            :to="kidsLearnPath()"
            size="xl"
            block
            :label="$t('kids.lesson.all')"
          />
        </template>
      </div>
    </UCard>

    <UCard>
      <div class="flex flex-col gap-4">
        <p class="text-xl font-bold">
          {{ $t('kids.home.practiceTitle') }}
        </p>
        <p class="text-muted">
          {{ $t('kids.home.practiceBody') }}
        </p>
        <UButton
          :to="kidsPracticePath()"
          size="xl"
          block
          color="neutral"
          variant="outline"
          icon="i-lucide-wallet"
          :label="$t('kids.nav.practice')"
        />
      </div>
    </UCard>

    <UCard>
      <div class="flex flex-col gap-4">
        <p class="text-xl font-bold">
          {{ $t('kids.share.title') }}
        </p>
        <p class="text-muted">
          {{ $t('kids.share.body') }}
        </p>
        <KidsShareButton
          block
          :title="$t('kids.title')"
          :text="$t('kids.share.invite')"
          :label="$t('kids.share.cta')"
        />
      </div>
    </UCard>

    <NuxtLink
      v-if="earned.length"
      :to="kidsBadgesPath()"
      class="focus-visible:outline-3 outline-primary/25 rounded-xl"
    >
      <span class="font-semibold">{{ $t('kids.badges.earned', { count: earned.length }) }}</span>
      <span class="mt-3 flex flex-wrap gap-3">
        <KidsBadge
          v-for="badge in earned.slice(-5)"
          :key="badge"
          :emoji="badgeLook(badge).emoji"
          earned
        />
      </span>
    </NuxtLink>
  </div>
</template>
