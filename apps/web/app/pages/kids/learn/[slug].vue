<script setup lang="ts">
import {
  KIDS_LESSON_SLUGS,
  kidsHomePath,
  kidsLearnPath,
  kidsLessonPath,
  kidsPracticePath,
  kidsStakePath
} from '#shared/kids'
import { kidsNextLesson } from '~/utils/kidsProgress'

definePageMeta({
  middleware: (to) => {
    if (!KIDS_LESSON_SLUGS.includes(String(to.params.slug))) {
      return navigateTo(kidsLearnPath(), { replace: true })
    }
  }
})

/** The lessons whose idea can be tried right away. */
const TRY_IT: Readonly<Record<string, 'practice' | 'stake'>> = {
  'what-is-a-wallet': 'practice',
  'sending-and-receiving': 'practice',
  'stablecoins': 'practice',
  'payment-codes-and-receipts': 'practice',
  'what-is-a-validator': 'stake',
  'staking-and-delegation': 'stake'
}

const route = useRoute()
const slug = computed(() => String(route.params.slug))
const { progress } = useKidsMode()
const { collection } = useKidsLessons()

const { data: lesson, error, status, refresh } = useAsyncData(
  () => `${collection.value}-${slug.value}`,
  () => queryCollection(collection.value).path(kidsLessonPath(slug.value)).first()
)

const tryIt = computed(() => TRY_IT[slug.value])
/** After this one in reading order, or else the first one still open. */
const next = computed(() =>
  KIDS_LESSON_SLUGS[KIDS_LESSON_SLUGS.indexOf(slug.value) + 1] ?? kidsNextLesson(progress.value)
)
</script>

<template>
  <div class="flex flex-col gap-6">
    <UButton
      :to="kidsLearnPath()"
      color="neutral"
      variant="link"
      icon="i-lucide-map"
      class="self-start"
      :label="$t('kids.lesson.all')"
    />

    <KidsLoadError
      v-if="error || (status === 'success' && !lesson)"
      @retry="refresh()"
    />
    <USkeleton
      v-else-if="!lesson"
      class="h-64 w-full"
    />

    <template v-else>
      <header class="flex flex-col gap-3">
        <span
          aria-hidden="true"
          class="text-6xl"
        >{{ lesson.emoji }}</span>
        <h1 class="text-3xl font-bold">
          {{ lesson.title }}
        </h1>
        <p class="text-muted text-lg">
          {{ lesson.description }}
        </p>
      </header>

      <ContentRenderer
        :value="lesson"
        class="text-lg"
      />

      <section class="bg-elevated rounded-xl p-5">
        <h2 class="text-lg font-bold">
          {{ $t('kids.lesson.words') }}
        </h2>
        <dl class="mt-3 flex flex-col gap-3">
          <div
            v-for="word in lesson.words"
            :key="word.term"
          >
            <dt class="font-semibold">
              {{ word.term }}
            </dt>
            <dd class="text-muted">
              {{ word.meaning }}
            </dd>
          </div>
        </dl>
      </section>

      <UButton
        v-if="tryIt"
        :to="tryIt === 'stake' ? kidsStakePath() : kidsPracticePath()"
        size="xl"
        block
        color="neutral"
        variant="outline"
        icon="i-lucide-flask-conical"
        :label="tryIt === 'stake' ? $t('kids.lesson.tryStake') : $t('kids.lesson.tryPractice')"
      />

      <section class="border-default flex flex-col gap-4 border-t pt-6">
        <h2 class="text-2xl font-bold">
          {{ $t('kids.exam.title') }}
        </h2>
        <KidsExam
          :key="`${collection}-${slug}`"
          :slug="slug"
          :questions="lesson.questions"
        >
          <template #passed>
            <UButton
              :to="next ? kidsLessonPath(next) : kidsHomePath()"
              size="xl"
              block
              trailing-icon="i-lucide-star"
              :label="next ? $t('kids.lesson.next') : $t('kids.nav.home')"
            />
          </template>
        </KidsExam>
      </section>
    </template>
  </div>
</template>
