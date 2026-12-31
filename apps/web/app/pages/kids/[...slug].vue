<script setup lang="ts">
import { kidsHomePath } from '#shared/kids'

// An unknown address under /kids goes back to the kids home, never to the main
// app's own 404 page.
definePageMeta({ middleware: () => navigateTo(kidsHomePath(), { replace: true }) })
</script>

<template>
  <div />
</template>
