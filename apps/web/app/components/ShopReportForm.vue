<script setup lang="ts">
// A visitor reports a shop for bad behavior, such as fraud. No account is
// needed, same as the rating card. The platform's admin reads each report and
// decides; nothing here takes the shop down or refunds a payment.
const props = defineProps<{
  shopId: string
}>()

const { t } = useI18n()
const api = useShopApi()

const REASONS = ['fraud', 'not_delivered', 'abuse', 'other'] as const

const open = ref(false)
const reason = ref<(typeof REASONS)[number]>('fraud')
const message = ref('')
const sending = ref(false)
const sent = ref(false)
const failure = ref('')

const reasons = computed(() =>
  REASONS.map(value => ({ value, label: t(`shopReport.reasons.${value}`) }))
)

/** The API wants at least 10 characters; the button waits for them too. */
const ready = computed(() => message.value.trim().length >= 10)

async function submit() {
  if (sending.value || !ready.value) return
  sending.value = true
  failure.value = ''
  try {
    await api.reportShop(props.shopId, { reason: reason.value, message: message.value })
    // The dialog was closed while the request was in flight: the closing reset
    // already ran, so a late answer must not show a stale thank-you next time.
    if (!open.value) return
    sent.value = true
  } catch (error) {
    failure.value = apiErrorMessage(error, t('shopReport.failure'))
  } finally {
    sending.value = false
  }
}

// Closing the dialog forgets the last report, so opening it again is a fresh form.
watch(open, (value) => {
  if (value) return
  sent.value = false
  failure.value = ''
  message.value = ''
  reason.value = 'fraud'
})
</script>

<template>
  <UButton
    type="button"
    variant="link"
    color="neutral"
    size="xs"
    :label="$t('shopReport.open')"
    @click="open = true"
  />
  <UModal
    v-model:open="open"
    :title="$t('shopReport.title')"
    :ui="{ content: 'sm:max-w-md' }"
  >
    <template #body>
      <div
        v-if="sent"
        class="flex flex-col gap-4"
      >
        <p class="flex items-center gap-1.5 text-sm">
          <UIcon
            name="i-lucide-check"
            class="size-4 text-success"
          />
          {{ $t('shopReport.thanks') }}
        </p>
        <div class="flex justify-end">
          <UButton
            type="button"
            :label="$t('shopReport.close')"
            color="neutral"
            variant="soft"
            @click="open = false"
          />
        </div>
      </div>

      <form
        v-else
        class="flex flex-col gap-3"
        @submit.prevent="submit"
      >
        <p class="text-xs text-muted">
          {{ $t('shopReport.help') }}
        </p>

        <UFormField :label="$t('shopReport.reasonLabel')">
          <USelect
            v-model="reason"
            :items="reasons"
            class="w-full"
          />
        </UFormField>

        <UFormField :label="$t('shopReport.messageLabel')">
          <UTextarea
            v-model="message"
            class="w-full"
            :placeholder="$t('shopReport.messagePlaceholder')"
            :maxlength="500"
            :rows="4"
            autoresize
          />
        </UFormField>

        <UAlert
          v-if="failure"
          color="error"
          variant="subtle"
          icon="i-lucide-circle-alert"
          :description="failure"
        />

        <div class="flex justify-end gap-2">
          <UButton
            type="button"
            :label="$t('shopReport.close')"
            color="neutral"
            variant="soft"
            @click="open = false"
          />
          <UButton
            type="submit"
            :label="$t('shopReport.submit')"
            :loading="sending"
            :disabled="!ready"
          />
        </div>
      </form>
    </template>
  </UModal>
</template>
