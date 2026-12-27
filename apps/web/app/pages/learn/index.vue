<script setup lang="ts">
import type { LearnLocale } from '#shared/learn'

const locale: LearnLocale = 'en'
</script>

<template>
  <LearnIndexPage :locale="locale" />
</template>
