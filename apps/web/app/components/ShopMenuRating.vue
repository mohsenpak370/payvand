<script setup lang="ts">
// Offers the buyer 1 to 5 stars for the shop after a payment settles. The paid
// invoice is the proof, so no account is needed. Sending a rating again changes
// it; this card is shown once per settled payment.
import StarRating from './StarRating.vue'

const props = defineProps<{
  shopId: string
  /** The paid invoice's address, which the rating endpoint finds it by. */
  invoiceId: string
}>()

const { t } = useI18n()
const api = useShopApi()

// Models, so a parent that shows the card in two places keeps one answer.
const rating = defineModel<number | null>('rating', { default: null })
const saved = defineModel<boolean>('saved', { default: false })
const sending = ref(false)
const failure = ref('')

async function submit() {
  if (sending.value || saved.value || rating.value === null) return
  sending.value = true
  failure.value = ''
  try {
    await api.rateShop(props.shopId, {
      invoice: props.invoiceId,
      rating: rating.value
    })
    saved.value = true
  } catch (error) {
    failure.value = apiErrorMessage(error, t('shopRating.failure'))
  } finally {
    sending.value = false
  }
}
</script>

<template>
  <div class="rounded-xl border border-default p-4">
    <h2 class="text-sm font-semibold">
      {{ $t('shopRating.title') }}
    </h2>
    <p class="mt-1 text-xs text-muted">
      {{ $t('shopRating.help') }}
    </p>

    <p
      v-if="saved"
      class="mt-3 flex items-center gap-1.5 text-sm"
    >
      <UIcon
        name="i-lucide-check"
        class="size-4 text-success"
      />
      {{ $t('shopRating.thanks') }}
    </p>

    <div
      v-else
      class="mt-3 flex flex-col gap-2"
    >
      <div class="flex flex-wrap items-center gap-2">
        <StarRating
          v-model="rating"
          :disabled="sending"
        />
        <UButton
          type="button"
          :label="$t('shopRating.submit')"
          size="sm"
          :loading="sending"
          :disabled="rating === null"
          @click="submit"
        />
      </div>
      <UAlert
        v-if="failure"
        color="error"
        variant="subtle"
        icon="i-lucide-circle-alert"
        :description="failure"
      />
    </div>
  </div>
</template>
