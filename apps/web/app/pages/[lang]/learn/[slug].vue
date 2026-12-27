<script setup lang="ts">
import type { LearnLocale } from '#shared/learn'
import { isLocalizedLearnLocale } from '#shared/learn'

const route = useRoute()
const { t } = useI18n()

// English lives at `/learn/<slug>`; the other four languages have their own
// folder so each one is a separate page a search engine can index.
if (!isLocalizedLearnLocale(route.params.lang)) {
  throw createError({ statusCode: 404, statusMessage: t('errors.pageNotFound.title'), fatal: true })
}
const locale = computed<LearnLocale>(() => route.params.lang as LearnLocale)
const slug = computed(() => String(route.params.slug ?? ''))
</script>

<template>
  <LearnGuidePage
    :locale="locale"
    :slug="slug"
  />
</template>
