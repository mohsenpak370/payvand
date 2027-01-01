<script setup lang="ts">
const route = useRoute()
const slug = computed(() => String(route.params.slug ?? ''))
</script>

<template>
  <BlogPostPage
    locale="en"
    :slug="slug"
  />
</template>
