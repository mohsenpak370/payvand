<script setup lang="ts">
import { CONTACT_EMAIL } from '#shared/site'

const { t } = useI18n()

useSeoMeta({
  title: t('contact.metaTitle'),
  description: t('contact.metaDescription')
})

/**
 * One address and what to put in the message, which is the whole page: a trust
 * page an assistant can read and quote. `CONTACT_EMAIL` is the same constant the
 * Organization schema and `llms.txt` publish, so there is one answer to "how do
 * I reach them".
 */
const sections = computed(() => [
  { key: 'help', title: t('contact.help.title'), body: t('contact.help.body') },
  { key: 'include', title: t('contact.include.title'), body: t('contact.include.body') },
  { key: 'time', title: t('contact.time.title'), body: t('contact.time.body') },
  { key: 'test', title: t('contact.test.title'), body: t('contact.test.body') }
])
</script>

<template>
  <UContainer class="py-8 lg:py-12">
    <UPage>
      <UPageHeader
        :title="$t('contact.title')"
        :description="$t('contact.description')"
      />

      <UPageBody class="max-w-3xl">
        <div class="space-y-10">
          <p class="text-muted leading-relaxed">
            {{ $t('contact.intro') }}
          </p>

          <section class="space-y-2">
            <h2 class="text-highlighted text-lg font-semibold">
              {{ $t('contact.emailLabel') }}
            </h2>
            <p>
              <a
                :href="`mailto:${CONTACT_EMAIL}`"
                class="text-primary text-lg font-medium underline-offset-4 hover:underline"
              >
                {{ CONTACT_EMAIL }}
              </a>
            </p>
            <p class="text-muted text-sm">
              {{ $t('contact.emailNote') }}
            </p>
          </section>

          <section
            v-for="section in sections"
            :key="section.key"
            class="space-y-3"
          >
            <h2 class="text-highlighted text-lg font-semibold">
              {{ section.title }}
            </h2>
            <p class="text-muted leading-relaxed">
              {{ section.body }}
            </p>
          </section>
        </div>
      </UPageBody>
    </UPage>
  </UContainer>
</template>
