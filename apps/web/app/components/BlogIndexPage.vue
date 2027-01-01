<script setup lang="ts">
import type { LearnLocale } from '#shared/learn'
import {
  blogAlternateLinks,
  blogIndexPath,
  blogMarkdownPath,
  blogPostPath,
  blogSlug
} from '#shared/blog'

const props = defineProps<{ locale: LearnLocale }>()

const { t } = useI18n()
const { effectiveLocale, collection, language } = await useBlogLocale(() => props.locale)

// The index only renders cards, so leave every post's body out of the payload;
// the post page fetches its own one.
const { data: posts } = await useAsyncData(
  () => `blog-posts-${effectiveLocale.value}`,
  () => queryCollection(collection.value)
    .select('path', 'title', 'description', 'publishedAt')
    .order('publishedAt', 'DESC')
    .all()
)

// Each card links inside the language being read, not always to English.
const items = computed(() => (posts.value ?? []).map(post => ({
  ...post,
  path: blogPostPath(effectiveLocale.value, blogSlug(post.path))
})))

const title = computed(() => t('blog.metaTitle'))
const description = computed(() => t('blog.metaDescription'))

useSeoMeta({
  title,
  description,
  ogTitle: title,
  ogDescription: description,
  twitterTitle: title,
  twitterDescription: description,
  robots: 'index, follow, max-image-preview:large'
})

const siteUrl = String(useRuntimeConfig().public.siteUrl ?? '').replace(/\/+$/, '')
const indexPath = computed(() => blogIndexPath(effectiveLocale.value))

useHead(() => ({
  link: [
    ...blogAlternateLinks(siteUrl),
    {
      rel: 'alternate',
      type: 'text/markdown',
      href: `${siteUrl}${blogMarkdownPath(effectiveLocale.value)}`
    }
  ],
  script: [{
    type: 'application/ld+json',
    innerHTML: JSON.stringify(blogIndexJsonLd(siteUrl, {
      title: title.value,
      description: description.value,
      path: indexPath.value,
      language: language.value,
      posts: items.value.map(post => ({
        title: post.title,
        path: post.path,
        publishedAt: post.publishedAt
      }))
    }))
  }]
}))

function formatDate(value: string) {
  return new Intl.DateTimeFormat(effectiveLocale.value, {
    day: 'numeric',
    month: 'long',
    year: 'numeric',
    timeZone: 'UTC'
  }).format(new Date(`${value}T00:00:00Z`))
}
</script>

<template>
  <div>
    <UPageHero
      :headline="$t('blog.hero.headline')"
      :title="$t('blog.hero.title')"
      :description="$t('blog.hero.description')"
      :ui="{ title: 'leading-tight' }"
    />

    <UPageSection>
      <p
        v-if="!items.length"
        class="text-muted text-center"
      >
        {{ $t('blog.empty') }}
      </p>
      <UPageGrid v-else>
        <UPageCard
          v-for="post in items"
          :key="post.path"
          icon="i-lucide-newspaper"
          :title="post.title"
          :description="post.description"
          :to="post.path"
          spotlight
        >
          <template #footer>
            <span class="text-muted inline-flex items-center gap-1.5 text-xs font-medium">
              <UIcon
                name="i-lucide-calendar"
                class="size-3.5 shrink-0"
              />
              <time :datetime="post.publishedAt">
                {{ $t('blog.publishedOn', { date: formatDate(post.publishedAt) }) }}
              </time>
            </span>
          </template>
        </UPageCard>
      </UPageGrid>
    </UPageSection>
  </div>
</template>
