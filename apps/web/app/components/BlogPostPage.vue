<script setup lang="ts">
import type { LearnLocale } from '#shared/learn'
import {
  blogAlternateLinks,
  blogIndexPath,
  blogMarkdownPath,
  blogPostPath
} from '#shared/blog'

const props = defineProps<{ locale: LearnLocale, slug: string }>()

const { t } = useI18n()
const { effectiveLocale, collection, language } = await useBlogLocale(() => props.locale)

// Content collections all carry `/blog/<slug>` as their path; the language
// lives in the collection, so every language shares the same slug.
const contentPath = computed(() => `/blog/${props.slug}`)

const { data: post } = await useAsyncData(
  () => `${collection.value}${contentPath.value}`,
  () => queryCollection(collection.value).path(contentPath.value).first()
)

if (!post.value) {
  throw createError({ statusCode: 404, statusMessage: t('blog.postNotFound'), fatal: true })
}

const title = computed(() => t('blog.postMetaTitle', { title: post.value?.title ?? '' }))
const description = computed(() => post.value?.description ?? '')

useSeoMeta({
  title,
  description,
  ogTitle: title,
  ogDescription: description,
  ogType: 'article',
  articlePublishedTime: computed(() => post.value?.publishedAt),
  articleModifiedTime: computed(() => post.value?.updatedAt),
  twitterTitle: title,
  twitterDescription: description,
  robots: 'index, follow, max-image-preview:large'
})

const siteUrl = String(useRuntimeConfig().public.siteUrl ?? '').replace(/\/+$/, '')
const postPath = computed(() => blogPostPath(effectiveLocale.value, props.slug))
const blogPath = computed(() => blogIndexPath(effectiveLocale.value))

useHead(() => {
  const page = post.value
  return {
    link: [
      ...blogAlternateLinks(siteUrl, props.slug),
      {
        rel: 'alternate',
        type: 'text/markdown',
        href: `${siteUrl}${blogMarkdownPath(effectiveLocale.value, props.slug)}`
      }
    ],
    script: page
      ? [{
          type: 'application/ld+json',
          innerHTML: JSON.stringify(blogPostingJsonLd(siteUrl, {
            title: page.title,
            description: page.description,
            path: postPath.value,
            blogPath: blogPath.value,
            publishedAt: page.publishedAt,
            updatedAt: page.updatedAt,
            language: language.value
          }))
        }]
      : []
  }
})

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
  <UContainer
    v-if="post"
    class="py-8 lg:py-12"
  >
    <UPage>
      <NuxtLink
        :to="blogIndexPath(effectiveLocale)"
        class="text-muted hover:text-primary inline-flex items-center gap-1.5 self-start text-sm font-medium underline-offset-4 hover:underline"
      >
        <UIcon
          name="i-lucide-arrow-left"
          class="size-4 shrink-0"
        />
        {{ $t('blog.allPosts') }}
      </NuxtLink>

      <UPageHeader
        :title="post.title"
        :description="post.description"
      >
        <template #headline>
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
      </UPageHeader>

      <UPageBody class="max-w-3xl">
        <ContentRenderer :value="post" />
      </UPageBody>
    </UPage>
  </UContainer>
</template>
