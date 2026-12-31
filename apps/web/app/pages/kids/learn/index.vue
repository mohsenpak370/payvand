<script setup lang="ts">
import { KIDS_CHAPTERS, kidsLessonPath } from '#shared/kids'
import { kidsLessonPassed } from '~/utils/kidsProgress'

const { progress } = useKidsMode()
const { lessons, error, refresh } = useKidsLessons()
</script>

<template>
  <div class="flex flex-col gap-8">
    <div>
      <h1 class="text-3xl font-bold">
        {{ $t('kids.learn.title') }}
      </h1>
      <p class="text-muted mt-2 text-lg">
        {{ $t('kids.learn.intro') }}
      </p>
    </div>

    <KidsLoadError
      v-if="error"
      @retry="refresh()"
    />

    <section
      v-for="chapter in KIDS_CHAPTERS"
      v-else
      :key="chapter.key"
      class="flex flex-col gap-3"
    >
      <h2 class="text-xl font-bold">
        <span aria-hidden="true">{{ chapter.emoji }}</span>
        {{ $t(`kids.chapters.${chapter.key}`) }}
      </h2>
      <NuxtLink
        v-for="slug in chapter.lessons"
        :key="slug"
        :to="kidsLessonPath(slug)"
        class="border-default hover:bg-elevated focus-visible:outline-3 outline-primary/25 flex min-h-16 items-center gap-4 rounded-xl border-2 p-4"
      >
        <span
          aria-hidden="true"
          class="text-3xl"
        >{{ lessons.get(slug)?.emoji }}</span>
        <span class="flex-1">
          <span class="block text-lg font-semibold">{{ lessons.get(slug)?.title }}</span>
          <span class="text-muted block text-sm">{{ lessons.get(slug)?.description }}</span>
        </span>
        <UBadge
          v-if="kidsLessonPassed(progress, slug)"
          color="success"
          variant="subtle"
          icon="i-lucide-check"
          :label="$t('kids.learn.done')"
        />
      </NuxtLink>
    </section>
  </div>
</template>
