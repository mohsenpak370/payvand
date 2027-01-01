<script setup>
// The copy lives in i18n/locales/<code>.json, so the document language and
// direction come from the same place the words do: the browser and a screen
// reader pronounce the page as the language it is actually written in, and a
// right-to-left locale lays the whole app out that way.
import { KIDS_OG_IMAGE_PATH, isKidsPath } from '#shared/kids'
import { canonicalPath } from '#shared/site'
import { MARK_BACKGROUND } from '~/utils/brand'

const { t, locale, locales } = useI18n()
const activeLocale = computed(() => locales.value.find(entry => entry.code === locale.value))

useHead({
  meta: [
    { name: 'viewport', content: 'width=device-width, initial-scale=1' },
    // Colors the browser UI (and the task switcher on Android) to match the
    // app rather than the browser default.
    { name: 'theme-color', content: MARK_BACKGROUND },
    // iOS ignores the manifest for the home-screen title and opens the app
    // full screen only when asked to; these are the two things it reads.
    { name: 'apple-mobile-web-app-title', content: 'Payvand' },
    { name: 'apple-mobile-web-app-capable', content: 'yes' },
    // The standard name for the same switch. Chrome reads this one and warns
    // that the Apple-only tag is deprecated when it appears on its own; the
    // Apple tag stays for the iOS versions that read nothing else.
    { name: 'mobile-web-app-capable', content: 'yes' }
  ],
  link: [
    { rel: 'icon', type: 'image/png', href: '/logo.png' },
    { rel: 'apple-touch-icon', sizes: '180x180', href: '/apple-touch-icon.png' }
  ],
  htmlAttrs: computed(() => ({
    lang: activeLocale.value?.language ?? String(locale.value),
    dir: activeLocale.value?.dir ?? 'ltr'
  }))
})

/*
 * The card a chat app, a social network or a search result shows when someone
 * shares the app. It is the 1200×630 PNG in `public/`, painted in the mark's own
 * navy and carrying this page's own words.
 *
 * The URL is absolute because a crawler does not resolve a relative one: it
 * fetches `og:image` outside any page. It comes from `siteUrl` rather than the
 * request's host, because a prerendered page would otherwise bake in whatever
 * origin built it (localhost during a build).
 */
const siteUrl = String(useRuntimeConfig().public.siteUrl ?? '').replace(/\/+$/, '')

/*
 * The one address each page should be cited by, query strings and fragments
 * dropped: an invoice link's payload lives in its path, so the path is kept.
 * A relative canonical would be resolved by the crawler against the page it
 * fetched, which is not always the origin the site is served from.
 */
const route = useRoute()
const canonical = computed(() => `${siteUrl}${canonicalPath(route.path)}`)

/* Kids mode has its own words and social card, because it speaks to a child and a parent. */
const isKids = computed(() => isKidsPath(route.path))
const title = computed(() => isKids.value ? t('kids.meta.title') : t('app.meta.title'))
const description = computed(() => isKids.value ? t('kids.meta.description') : t('app.meta.description'))
const ogImage = computed(() => `${siteUrl}${isKids.value ? KIDS_OG_IMAGE_PATH : '/og.png'}`)

useHead({
  link: [{ rel: 'canonical', href: canonical }]
})

useSeoMeta({
  title,
  description,
  ogTitle: title,
  ogDescription: description,
  ogImage,
  // The description already says what the image shows, in the page's language.
  ogImageAlt: description,
  ogImageWidth: 1200,
  ogImageHeight: 630,
  ogImageType: 'image/png',
  ogType: 'website',
  ogSiteName: 'Payvand',
  twitterCard: 'summary_large_image',
  twitterTitle: title,
  twitterDescription: description,
  twitterImage: ogImage
})
</script>

<template>
  <UApp>
    <NuxtPwaManifest />

    <!--
      Each layout owns its own chrome: `default` renders the header and
      footer, `auth` the split sign-in screen, and `blank` the full-viewport
      payment and password-reset pages. Pages that want no app chrome pick
      the layout instead of toggling header/footer flags.
    -->
    <NuxtLayout>
      <NuxtPage />
    </NuxtLayout>
  </UApp>
</template>
