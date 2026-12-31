<script setup lang="ts">
import { kidsHomePath } from '#shared/kids'

const SECTIONS = ['intro', 'device', 'progress', 'clear'] as const
const { profile, exitAsked } = useKidsMode()
</script>

<template>
  <div class="flex flex-col gap-5">
    <h1 class="text-3xl font-bold">
      {{ $t('kids.parents.title') }}
    </h1>
    <p
      v-for="section in SECTIONS"
      :key="section"
      class="leading-relaxed"
    >
      {{ $t(`kids.parents.${section}`) }}
    </p>
    <div class="flex flex-col gap-2 sm:flex-row">
      <UButton
        :to="kidsHomePath()"
        size="xl"
        icon="i-lucide-house"
        :label="$t('kids.nav.home')"
      />
      <UButton
        v-if="profile"
        size="xl"
        color="error"
        variant="outline"
        icon="i-lucide-trash-2"
        :label="$t('kids.exitDelete')"
        @click="exitAsked = true"
      />
    </div>
  </div>
</template>
