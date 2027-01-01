<script setup lang="ts">
/**
 * The one language picker. The header, the mobile menu, Kids mode and the
 * settings tab use it, so the list and the URL change are the same everywhere.
 * The button shows a flag and a code, and the list shows full names. `row` is
 * the full-width look that matches the links in the mobile menu, and `ghost`
 * drops the border to match the buttons in the desktop header.
 */
import type { LearnLocale } from '#shared/learn'
import { useLanguageSwitch } from '~/composables/useLanguageSwitch'

withDefaults(defineProps<{ size?: 'sm' | 'md' | 'lg', row?: boolean, ghost?: boolean }>(), { size: 'md' })

const { t } = useI18n()
const { items, choice, current } = useLanguageSwitch()

// Written out in full, and here rather than in the composable: the icon scan
// only bundles names it can read in a .vue file.
const FLAGS: Record<LearnLocale, string> = {
  en: 'i-circle-flags-us',
  fa: 'i-circle-flags-ir',
  fr: 'i-circle-flags-fr',
  de: 'i-circle-flags-de',
  es: 'i-circle-flags-es',
  ja: 'i-circle-flags-jp',
  ko: 'i-circle-flags-kr'
}
const flaggedItems = computed(() => items.value.map(item => ({ ...item, icon: FLAGS[item.value as LearnLocale] })))
const flag = computed(() => FLAGS[choice.value as LearnLocale])
</script>

<template>
  <USelect
    v-model="choice"
    :items="flaggedItems"
    :size="size"
    :variant="row ? 'soft' : ghost ? 'ghost' : 'outline'"
    :icon="row ? 'i-lucide-languages' : flag"
    :aria-label="`${t('settings.languageTitle')}: ${current?.label ?? choice}`"
    :class="row ? 'w-full bg-elevated text-sm font-medium' : undefined"
    :ui="{
      leadingIcon: row ? 'text-default' : undefined,
      value: row ? 'flex flex-1 items-center gap-1.5' : undefined,
      content: row ? undefined : 'w-44'
    }"
  >
    <template v-if="row">
      <span>{{ t('settings.languageTitle') }}</span>
      <UIcon
        :name="flag"
        class="ms-auto size-4 shrink-0"
      />
      <span>{{ current?.code }}</span>
    </template>
    <template v-else>
      {{ current?.code }}
    </template>
  </USelect>
</template>
