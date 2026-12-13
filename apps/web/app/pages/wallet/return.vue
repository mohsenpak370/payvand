<script setup lang="ts">
/**
 * Plan 0022, Phase 1 probe — throwaway.
 *
 * Where a wallet's deep link sends its answer. It runs in whichever browser iOS
 * chose, which is the whole point: it posts the query string to the API and the
 * installed app reads it back. It has no session of this app and needs none.
 */
definePageMeta({ layout: 'default' })
useSeoMeta({ title: 'Wallet answer' })

const state = ref<'posting' | 'posted' | 'failed'>('posting')

onMounted(async () => {
  try {
    await $fetch('/api/wallet/probe', {
      method: 'POST',
      body: { answer: window.location.search }
    })
    state.value = 'posted'
  } catch {
    state.value = 'failed'
  }
})
</script>

<template>
  <UPageSection
    title="Wallet answer"
    description="Phase 1 probe: this page posts the wallet's answer so the app can read it."
  >
    <div class="mx-auto flex w-full max-w-xl flex-col gap-4">
      <UAlert
        v-if="state === 'posting'"
        color="neutral"
        variant="subtle"
        icon="i-lucide-loader"
        description="Posting the answer…"
      />
      <UAlert
        v-else-if="state === 'posted'"
        color="success"
        variant="subtle"
        icon="i-lucide-check"
        title="The answer is posted"
        description="Close this page and open Payvand from your Home Screen. The app is waiting for it."
      />
      <UAlert
        v-else
        color="error"
        variant="subtle"
        icon="i-lucide-circle-alert"
        title="The answer was not posted"
        description="The API did not take it. Check that the API is running, then try the connect again."
      />

      <div class="flex justify-center">
        <UButton
          to="/wallet/probe"
          label="Back to the probe"
          color="neutral"
          variant="soft"
        />
      </div>
    </div>
  </UPageSection>
</template>
