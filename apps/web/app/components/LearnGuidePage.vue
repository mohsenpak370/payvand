<script setup lang="ts">
import type { LearnLocale } from '#shared/learn'
import { learnAlternateLinks, learnGuidePath, learnIndexPath, learnSlug } from '#shared/learn'

const props = defineProps<{ locale: LearnLocale, slug: string }>()

const { t } = useI18n()
const { effectiveLocale, collection, language } = await useLearnLocale(() => props.locale)

// Content collections all carry `/learn/<slug>` as their path; the language
// lives in the collection, so every language shares the same slug.
const contentPath = computed(() => `/learn/${props.slug}`)

const { data: guide } = await useAsyncData(
  () => `${collection.value}${contentPath.value}`,
  () => queryCollection(collection.value).path(contentPath.value).first()
)

if (!guide.value) {
  throw createError({ statusCode: 404, statusMessage: t('learn.guideNotFound'), fatal: true })
}

// Previous/next inside the collection, which is what makes the guides read as
// a course rather than a pile of pages.
const { data: surround } = await useAsyncData(
  () => `${collection.value}${contentPath.value}-surround`,
  () => queryCollectionItemSurroundings(collection.value, contentPath.value, { fields: ['description'] })
)

// Those neighbours keep the language's URL too.
const localizedSurround = computed(() => (surround.value ?? []).map(entry =>
  entry
    ? { ...entry, path: learnGuidePath(effectiveLocale.value, learnSlug(entry.path)) }
    : entry
))

// Toward the reading badges. The slug is the same in every language, so a
// guide counts once however it is read.
usePageVisit(() => `learn/${props.slug}`)

const title = computed(() => t('learn.guideMetaTitle', { title: guide.value?.title ?? '' }))
const description = computed(() => guide.value?.description ?? '')

function formatGuideDate(value: string) {
  return new Intl.DateTimeFormat(language.value, {
    day: 'numeric',
    month: 'long',
    year: 'numeric',
    timeZone: 'UTC'
  }).format(new Date(`${value}T00:00:00Z`))
}

useSeoMeta({
  title,
  description,
  ogTitle: title,
  ogDescription: description,
  twitterTitle: title,
  twitterDescription: description
})

const siteUrl = String(useRuntimeConfig().public.siteUrl ?? '')

// The guide's own title, description, and dates as an Article, so a search
// engine can name the piece and know when it changed without reading the page.
// Reactive so moving to another guide updates the hreflang links and data.
useHead(() => {
  const page = guide.value
  return {
    link: learnAlternateLinks(siteUrl, props.slug),
    script: page
      ? [{
          type: 'application/ld+json',
          innerHTML: JSON.stringify(guideJsonLd(
            page.title,
            page.description,
            page.publishedAt,
            page.updatedAt
          ))
        }]
      : []
  }
})
</script>

<template>
  <UContainer
    v-if="guide"
    class="py-8 lg:py-12"
  >
    <!--
      UPage lays out columns but adds no gutter of its own, so the container
      above supplies the padding and max width every other page gets from
      UPageHero / UPageSection.
    -->
    <UPage>
      <!-- Back to the index, above the title rather than under it: a reader
           who arrived from a search result should be able to leave the way
           they came without reading the article first. Styled like the
           header's own text links so it reads as navigation, not an action. -->
      <NuxtLink
        :to="learnIndexPath(effectiveLocale)"
        class="text-muted hover:text-primary inline-flex items-center gap-1.5 self-start text-sm font-medium underline-offset-4 hover:underline"
      >
        <UIcon
          name="i-lucide-arrow-left"
          class="size-4 shrink-0"
        />
        {{ $t('learn.allGuides') }}
      </NuxtLink>

      <UPageHeader
        :title="guide.title"
        :description="guide.description"
      >
        <!-- Same label as the card on the index: this one assumes more. -->
        <template #headline>
          <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
            <UBadge
              v-if="guide.level === 'technical'"
              :label="$t('learn.technicalDiscussion')"
              icon="i-lucide-cpu"
              color="neutral"
              variant="subtle"
            />
            <span class="text-muted inline-flex items-center gap-1.5 text-xs font-medium">
              <UIcon
                name="i-lucide-calendar"
                class="size-3.5 shrink-0"
              />
              <time :datetime="guide.publishedAt">
                {{ $t('learn.publishedOn', { date: formatGuideDate(guide.publishedAt) }) }}
              </time>
            </span>
            <span
              v-if="guide.updatedAt !== guide.publishedAt"
              class="text-muted inline-flex items-center gap-1.5 text-xs font-medium"
            >
              <UIcon
                name="i-lucide-refresh-cw"
                class="size-3.5 shrink-0"
              />
              <time :datetime="guide.updatedAt">
                {{ $t('learn.updatedOn', { date: formatGuideDate(guide.updatedAt) }) }}
              </time>
            </span>
          </div>
        </template>
      </UPageHeader>

      <UPageBody class="max-w-3xl">
        <!-- Prose components come from @nuxt/ui, so headings, lists and quotes
             pick up the app's own typography and colours. -->
        <ContentRenderer :value="guide" />

        <UContentSurround :surround="localizedSurround" />
      </UPageBody>
    </UPage>
  </UContainer>
</template>
