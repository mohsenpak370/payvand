<script setup lang="ts">
import { kidsParentsPath } from '#shared/kids'

/**
 * Around every /kids page: the flag, the first screen, and the lock that sends
 * any way out, the browser's back button included, to the exit confirm.
 */
definePageMeta({ layout: 'kids', middleware: 'kids' })

const { t } = useI18n()
useSeoMeta({ title: () => t('kids.title'), robots: 'noindex' })

const route = useRoute()
const { profile, exitAsked, load, start } = useKidsMode()
load()

/** The parent note is readable before anything is filled in. */
const needsSetup = computed(() => !profile.value && route.path !== kidsParentsPath())

onBeforeRouteLeave(() => {
  if (!profile.value) return true
  exitAsked.value = true
  return false
})
</script>

<template>
  <div>
    <KidsSetup
      v-if="needsSetup"
      @start="start"
    />
    <NuxtPage v-else />
  </div>
</template>
