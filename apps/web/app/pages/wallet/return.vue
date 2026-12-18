<script setup lang="ts">
/**
 * Plan 0022: where a wallet's deep link sends its answer.
 *
 * It runs in whichever browser the wallet chose — on iOS that is Safari, never
 * the installed app — and has no session of this app. It posts the answer to
 * the wallet session the app opened, and the app reads it when the person goes
 * back to it. The answer is sealed to the app's own key, so nothing here or on
 * the server can read it.
 *
 * Without a session in the link this is the Phase 1 probe's return, which only
 * a development build serves.
 */
import { splitWalletReturn } from '~/utils/walletReturn'

const { t } = useI18n()
useSeoMeta({ title: t('walletReturn.metaTitle') })

const base = useRuntimeConfig().public.apiBase ?? ''
const state = ref<'posting' | 'posted' | 'failed'>('posting')

onMounted(async () => {
  const parts = splitWalletReturn(window.location.search)
  try {
    if (parts) {
      await $fetch(`${base}/api/wallet/sessions/${encodeURIComponent(parts.sessionId)}/answer`, {
        method: 'POST',
        body: { key: parts.answerKey, answer: parts.answer }
      })
    } else {
      await $fetch(`${base}/api/wallet/probe`, {
        method: 'POST',
        body: { answer: window.location.search }
      })
    }
    state.value = 'posted'
  } catch {
    state.value = 'failed'
  }
})
</script>

<template>
  <UPageSection :title="$t('walletReturn.title')">
    <div class="mx-auto flex w-full max-w-xl flex-col gap-4">
      <UAlert
        v-if="state === 'posting'"
        color="neutral"
        variant="subtle"
        icon="i-lucide-loader"
        :description="$t('walletReturn.posting')"
      />
      <UAlert
        v-else-if="state === 'posted'"
        color="success"
        variant="subtle"
        icon="i-lucide-check"
        :title="$t('walletReturn.postedTitle')"
        :description="$t('walletReturn.posted')"
      />
      <UAlert
        v-else
        color="error"
        variant="subtle"
        icon="i-lucide-circle-alert"
        :title="$t('walletReturn.failedTitle')"
        :description="$t('walletReturn.failed')"
      />
    </div>
  </UPageSection>
</template>
