<script setup lang="ts">
import { MAX_EMAIL_LENGTH } from '~/utils/inputLimits'

// Offers to email the buyer a receipt for an invoice they just paid.
//
// The parent shows this only once the checkout has seen the invoice settle: the
// buyer has proof of payment before it appears, and an abandoned invoice
// collects no address. The address lives in this component and nowhere else —
// no storage, no URL, no analytics — and leaving it (back to the menu) forgets
// it. A failure keeps it typed, so trying again is one tap.
const props = defineProps<{
  shopId: string
  /** The paid invoice's address, which the receipt endpoint finds it by. */
  invoiceId: string
}>()

const { t } = useI18n()
const api = useShopApi()

const email = ref('')
const sending = ref(false)
const sent = ref(false)
const failure = ref('')

async function send() {
  if (sending.value || sent.value) return
  sending.value = true
  failure.value = ''
  try {
    await api.emailReceipt(props.shopId, {
      invoice: props.invoiceId,
      email: email.value.trim()
    })
    sent.value = true
  } catch (error) {
    failure.value = apiErrorMessage(error, t('shopMenu.receiptFailure'))
  } finally {
    sending.value = false
  }
}
</script>

<template>
  <div class="mt-4 rounded-xl border border-default p-4">
    <h2 class="text-sm font-semibold">
      {{ $t('shopMenu.receiptTitle') }}
    </h2>
    <p class="mt-1 text-xs text-muted">
      {{ $t('shopMenu.receiptHelp') }}
    </p>

    <p
      v-if="sent"
      class="mt-3 flex items-center gap-1.5 text-sm"
    >
      <UIcon
        name="i-lucide-check"
        class="size-4 text-success"
      />
      {{ $t('shopMenu.receiptSent') }}
    </p>

    <form
      v-else
      class="mt-3 flex flex-col gap-2"
      @submit.prevent="send"
    >
      <UFormField :label="$t('shopMenu.receiptLabel')">
        <UInput
          v-model="email"
          :maxlength="MAX_EMAIL_LENGTH"
          type="email"
          autocomplete="email"
          required
          class="w-full"
        />
      </UFormField>
      <UAlert
        v-if="failure"
        color="error"
        variant="subtle"
        icon="i-lucide-circle-alert"
        :description="failure"
      />
      <UButton
        type="submit"
        :label="$t('shopMenu.receiptSend')"
        icon="i-lucide-mail"
        block
        :loading="sending"
        :disabled="!email.trim()"
      />
    </form>
  </div>
</template>
