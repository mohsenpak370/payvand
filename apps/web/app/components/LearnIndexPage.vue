<script setup lang="ts">
import type { LearnLocale } from '#shared/learn'
import { learnAlternateLinks, learnGuidePath, learnSlug } from '#shared/learn'

const props = defineProps<{ locale: LearnLocale }>()

const { t } = useI18n()
const { effectiveLocale, collection } = await useLearnLocale(() => props.locale)

// Reading order is the `order` field, not the filenames, so guides can be
// slotted in without renaming anything. The index only renders cards, so leave
// every guide's body out of the payload; the article page fetches its own one.
const { data: guides } = await useAsyncData(
  () => `learn-guides-${effectiveLocale.value}`,
  () => queryCollection(collection.value)
    .select('path', 'title', 'description', 'category', 'order', 'level')
    .order('order', 'ASC')
    .all()
)

// Each card links inside the language being read, not always to English.
const items = computed(() => (guides.value ?? []).map(guide => ({
  ...guide,
  path: learnGuidePath(effectiveLocale.value, learnSlug(guide.path))
})))

const title = computed(() => t('learn.metaTitle'))
const description = computed(() => t('learn.metaDescription'))

useSeoMeta({
  title,
  description,
  ogTitle: title,
  ogDescription: description,
  twitterTitle: title,
  twitterDescription: description
})

const siteUrl = String(useRuntimeConfig().public.siteUrl ?? '')
useHead({ link: learnAlternateLinks(siteUrl) })

// Each card's overlay link announces its title, and that label is written into
// the prerendered markup. Hydration keeps the attribute, so the grid is drawn
// again once the client knows the reader's language and the cards can announce
// the localized titles they already show.
const hydrated = ref(false)
onMounted(() => {
  hydrated.value = true
})

const groups = computed(() => [
  {
    key: 'basics',
    title: t('learn.groups.basics.title'),
    description: t('learn.groups.basics.description'),
    icon: 'i-lucide-book-open',
    items: items.value.filter(guide => guide.category === 'basics')
  },
  {
    key: 'solana',
    title: t('learn.groups.solana.title'),
    description: t('learn.groups.solana.description'),
    icon: 'i-lucide-zap',
    items: items.value.filter(guide => guide.category === 'solana')
  },
  {
    key: 'payvand',
    title: t('learn.groups.payvand.title'),
    description: t('learn.groups.payvand.description'),
    icon: 'i-lucide-qr-code',
    items: items.value.filter(guide => guide.category === 'payvand')
  },
  {
    key: 'safety',
    title: t('learn.groups.safety.title'),
    description: t('learn.groups.safety.description'),
    icon: 'i-lucide-shield-check',
    items: items.value.filter(guide => guide.category === 'safety')
  },
  {
    key: 'technical',
    title: t('learn.groups.technical.title'),
    description: t('learn.groups.technical.description'),
    icon: 'i-lucide-cpu',
    items: items.value.filter(guide => guide.category === 'technical')
  }
])
</script>

<template>
  <div>
    <UPageHero
      :headline="$t('learn.hero.headline')"
      :title="$t('learn.hero.title')"
      :description="$t('learn.hero.description')"
      :ui="{ title: 'leading-tight' }"
    />

    <!--
      One section per category, each a grid of the guides inside it. The whole
      card is the link, so the title and description are the only affordances
      needed.
    -->
    <UPageSection
      v-for="group in groups"
      :id="group.key"
      :key="group.key"
      :title="group.title"
      :description="group.description"
    >
      <UPageGrid :key="hydrated ? 'client' : 'prerendered'">
        <UPageCard
          v-for="guide in group.items"
          :key="guide.path"
          :icon="group.icon"
          :title="guide.title"
          :description="guide.description"
          :to="guide.path"
          spotlight
        >
          <!-- Marks the deep-dive guides so a beginner can skip them. -->
          <template
            v-if="guide.level === 'technical'"
            #footer
          >
            <UBadge
              :label="$t('learn.technicalBadge')"
              icon="i-lucide-cpu"
              color="neutral"
              variant="subtle"
              size="sm"
            />
          </template>
        </UPageCard>
      </UPageGrid>
    </UPageSection>

    <UPageSection>
      <p class="text-muted text-sm">
        {{ $t('learn.disclaimer') }}
      </p>
    </UPageSection>
  </div>
</template>
