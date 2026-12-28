<script setup lang="ts">
// Five stars from 1 to 5, as a choice on a form. The parent owns the value;
// clicking a star sets it, and the whole group is disabled while a save runs.
import StarIcon from './StarIcon.vue'

const props = withDefaults(defineProps<{
  modelValue: number | null
  disabled?: boolean
  size?: 'sm' | 'md'
}>(), { disabled: false, size: 'md' })

const emit = defineEmits<{ 'update:modelValue': [number] }>()

const { t } = useI18n()

const starClass = computed(() => props.size === 'sm' ? 'size-4' : 'size-6')
</script>

<template>
  <div
    class="inline-flex items-center gap-0.5"
    role="radiogroup"
    :aria-label="t('shopRating.ratingLabel')"
  >
    <button
      v-for="star in 5"
      :key="star"
      type="button"
      role="radio"
      :aria-checked="modelValue === star"
      :aria-label="t('shopRating.starLabel', { star })"
      :disabled="disabled"
      class="rounded p-0.5 transition-colors disabled:cursor-default"
      @click="emit('update:modelValue', star)"
    >
      <StarIcon
        :filled="modelValue !== null && star <= modelValue"
        :class="starClass"
      />
    </button>
  </div>
</template>
