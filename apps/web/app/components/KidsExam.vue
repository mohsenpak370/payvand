<script setup lang="ts">
import { computed, ref } from 'vue'
import { useKidsMode } from '~/composables/useKidsMode'
import { useTransactionSounds } from '~/composables/useTransactionSounds'

/** One lesson's exam. Give it a new key per lesson: its answers are its own. */
const props = defineProps<{
  slug: string
  questions: readonly { id: string, prompt: string, choices: string[] }[]
}>()

const { submitExam } = useKidsMode()
const { playKidsPass, playFailure } = useTransactionSounds()

const chosen = ref<(number | null)[]>(props.questions.map(() => null))
/** One flag per question after a submit; empty while answering. */
const marks = ref<boolean[]>([])
const answered = computed(() => chosen.value.every(choice => choice !== null))
const passed = computed(() => marks.value.length > 0 && marks.value.every(Boolean))

function submit() {
  if (!answered.value || marks.value.length) return
  const result = submitExam(props.slug, chosen.value)
  marks.value = result.correct
  if (result.passed) playKidsPass()
  else playFailure()
}

/** Keeps the right answers and clears the others, so only those are asked again. */
function retry() {
  chosen.value = chosen.value.map((choice, index) => marks.value[index] ? choice : null)
  marks.value = []
}
</script>

<template>
  <form
    class="flex flex-col gap-6"
    @submit.prevent="submit"
  >
    <fieldset
      v-for="(question, index) in questions"
      :key="question.id"
      :disabled="marks.length > 0"
      class="flex flex-col gap-2"
    >
      <legend class="mb-2 text-lg font-semibold">
        {{ question.prompt }}
      </legend>
      <label
        v-for="(choice, option) in question.choices"
        :key="option"
        class="has-focus-visible:outline-3 outline-primary/25 flex min-h-12 cursor-pointer items-center gap-3 rounded-xl border-2 px-4 py-3"
        :class="chosen[index] === option ? 'border-primary bg-primary/10' : 'border-default hover:bg-elevated'"
      >
        <input
          v-model="chosen[index]"
          type="radio"
          :name="question.id"
          :value="option"
          class="accent-primary size-5 shrink-0"
        >
        {{ choice }}
      </label>
      <p
        v-if="marks.length"
        class="flex items-center gap-2 font-medium"
        :class="marks[index] ? 'text-success' : 'text-warning'"
      >
        <UIcon
          :name="marks[index] ? 'i-lucide-circle-check' : 'i-lucide-lightbulb'"
          class="size-5 shrink-0"
        />
        {{ marks[index] ? $t('kids.exam.right') : $t('kids.exam.wrong') }}
      </p>
    </fieldset>

    <div
      aria-live="polite"
      class="flex flex-col gap-3"
    >
      <UButton
        v-if="!marks.length"
        type="submit"
        size="xl"
        block
        icon="i-lucide-check"
        :disabled="!answered"
        :label="$t('kids.exam.submit')"
      />
      <template v-else-if="passed">
        <p class="text-success text-xl font-bold">
          {{ $t('kids.exam.passed') }}
        </p>
        <slot name="passed" />
      </template>
      <template v-else>
        <p class="text-lg font-semibold">
          {{ $t('kids.exam.failed') }}
        </p>
        <UButton
          type="button"
          size="xl"
          block
          icon="i-lucide-rotate-ccw"
          :label="$t('kids.exam.retry')"
          @click="retry"
        />
      </template>
    </div>
  </form>
</template>
