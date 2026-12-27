<script setup lang="ts">
// Shown on a seller's shop pages when the subscription has expired: the page
// stays usable, but new shop changes and payments stop after the grace window.
// The renew button leads to the subscription card where payment is started.
const purchase = useSubscriptionPurchase()
const { t } = useI18n()

function dateLabel(seconds: number): string {
  if (!seconds) return ''
  return new Date(seconds * 1000).toLocaleDateString()
}

const expiredOn = computed(() => dateLabel(purchase.status.value?.expires_at_unix ?? 0))
const graceUntil = computed(() => dateLabel(purchase.status.value?.grace_until_unix ?? 0))
const description = computed(() => {
  if (!purchase.expired.value) return ''
  return purchase.inGrace.value
    ? t('subscription.graceDescription', { date: expiredOn.value, graceDate: graceUntil.value })
    : t('subscription.blockedDescription', { date: expiredOn.value })
})

onMounted(() => {
  if (!purchase.status.value) void purchase.load()
})
</script>

<template>
  <div
    v-if="purchase.expired.value"
    data-subscription-state="expired"
    class="flex flex-col gap-3 rounded-xl border p-4 sm:flex-row sm:items-center sm:justify-between"
    :class="purchase.inGrace.value ? 'border-warning/40 bg-warning/5' : 'border-error/40 bg-error/5'"
  >
    <div class="min-w-0">
      <p class="text-sm font-semibold">
        {{ $t('subscription.expiredTitle') }}
      </p>
      <p class="mt-1 text-xs text-muted">
        {{ description }}
      </p>
    </div>
    <UButton
      to="/shops"
      :label="$t('subscription.renew')"
      icon="i-lucide-refresh-cw"
      color="primary"
      size="sm"
      class="shrink-0 self-start sm:self-auto"
    />
  </div>
</template>
