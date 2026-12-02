<script setup lang="ts">
import { setResponseStatus } from 'h3'

const { t } = useI18n()

/*
 * A missing address is still a page. It says so in the site's own words, keeps
 * the 404 status so a crawler does not index it, and points at the map and the
 * pages that answer the usual questions.
 *
 * The status is set here rather than left to the framework, because the
 * framework answers a request that does not accept HTML with JSON — and an agent
 * asking for Markdown should get a page it can read. `server/plugins/
 * markdown-not-found.ts` swaps this page's HTML for the Markdown one when the
 * request asks for it.
 */
const event = useRequestEvent()
if (event) setResponseStatus(event, 404, 'Not Found')

useSeoMeta({
  title: t('errors.pageNotFound.title'),
  description: t('errors.pageNotFound.body'),
  robots: 'noindex'
})
</script>

<template>
  <UContainer class="py-8 lg:py-12">
    <UPage>
      <UPageHeader
        :title="$t('errors.pageNotFound.title')"
        :description="$t('errors.pageNotFound.body')"
      />

      <UPageBody class="max-w-3xl">
        <ul class="text-muted list-disc space-y-2 ps-5 leading-relaxed">
          <li>
            <NuxtLink
              to="/"
              class="text-primary underline-offset-4 hover:underline"
            >
              {{ $t('errors.pageNotFound.home') }}
            </NuxtLink>
          </li>
          <li>
            <NuxtLink
              to="/sitemap.xml"
              class="text-primary underline-offset-4 hover:underline"
            >
              {{ $t('errors.pageNotFound.sitemap') }}
            </NuxtLink>
          </li>
          <li>
            <NuxtLink
              to="/llms.txt"
              class="text-primary underline-offset-4 hover:underline"
            >
              {{ $t('errors.pageNotFound.llms') }}
            </NuxtLink>
          </li>
          <li>
            <NuxtLink
              to="/contact"
              class="text-primary underline-offset-4 hover:underline"
            >
              {{ $t('errors.pageNotFound.contact') }}
            </NuxtLink>
          </li>
        </ul>
      </UPageBody>
    </UPage>
  </UContainer>
</template>
