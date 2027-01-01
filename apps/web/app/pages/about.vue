<script setup lang="ts">
const { t } = useI18n()

useSeoMeta({
  title: t('about.metaTitle'),
  description: t('about.metaDescription')
})

/**
 * What the page says, in the order a reader asks it: what this is, what its
 * name means, why someone built it, how a payment settles, what it deliberately
 * is not, what this deployment can do, why it is safe, and where to keep
 * reading. The same sentences are in `server/utils/documents.ts`, so the page
 * and the Markdown an agent receives do not disagree.
 */
const sections = computed(() => [
  { key: 'what', title: t('about.what.title'), body: t('about.what.body') },
  { key: 'name', title: t('about.name.title'), body: t('about.name.body') },
  { key: 'why', title: t('about.why.title'), body: t('about.why.body') },
  { key: 'how', title: t('about.how.title'), body: t('about.how.body') },
  { key: 'not', title: t('about.not.title'), body: t('about.not.body') },
  { key: 'test', title: t('about.test.title'), body: t('about.test.body') }
])

const more = computed(() => [
  { to: '/learn', label: t('about.more.learn') },
  { to: '/contact', label: t('about.more.contact') },
  { to: '/privacy', label: t('about.more.privacy') }
])
</script>

<template>
  <UContainer class="py-8 lg:py-12">
    <UPage>
      <UPageHeader
        :title="$t('about.title')"
        :description="$t('about.description')"
      />

      <UPageBody class="max-w-3xl">
        <div class="space-y-10">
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

          <section class="space-y-4">
            <h2 class="text-highlighted text-lg font-semibold">
              {{ $t('safety.title') }}
            </h2>
            <p class="text-muted leading-relaxed">
              {{ $t('safety.description') }}
            </p>
            <SafetyPoints />
          </section>

          <section class="space-y-3">
            <h2 class="text-highlighted text-lg font-semibold">
              {{ $t('about.more.title') }}
            </h2>
            <ul class="text-muted list-disc space-y-2 ps-5 leading-relaxed">
              <li
                v-for="link in more"
                :key="link.to"
              >
                <NuxtLink
                  :to="link.to"
                  class="text-primary underline-offset-4 hover:underline"
                >
                  {{ link.label }}
                </NuxtLink>
              </li>
            </ul>
          </section>
        </div>
      </UPageBody>
    </UPage>
  </UContainer>
</template>
