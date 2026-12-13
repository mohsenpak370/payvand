<script setup lang="ts">
/**
 * A password field with a button that shows what was typed, so someone on a
 * phone keyboard can check the password before they send it. Every form that
 * asks for a password uses this field, so the eye and its words are the same
 * wherever a password is asked for.
 */
const props = defineProps<{
  modelValue: string
  label: string
  name: string
  autocomplete: string
  placeholder?: string
  help?: string
}>()

const emit = defineEmits<{ 'update:modelValue': [string] }>()

const visible = ref(false)
</script>

<template>
  <UFormField
    :label="props.label"
    :help="props.help"
  >
    <UInput
      :model-value="props.modelValue"
      :type="visible ? 'text' : 'password'"
      :name="props.name"
      :autocomplete="props.autocomplete"
      :placeholder="props.placeholder"
      class="w-full"
      @update:model-value="emit('update:modelValue', String($event))"
    >
      <!-- The switch sits inside the field, where the eye of a browser's own
           password box is, so it is found without reading the form. -->
      <template #trailing>
        <UButton
          type="button"
          :icon="visible ? 'i-lucide-eye-off' : 'i-lucide-eye'"
          color="neutral"
          variant="link"
          size="xs"
          :aria-label="visible ? $t('common.hidePassword') : $t('common.showPassword')"
          :aria-pressed="visible"
          @click="visible = !visible"
        />
      </template>
    </UInput>
  </UFormField>
</template>
