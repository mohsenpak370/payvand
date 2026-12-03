<script setup lang="ts">
// The basket stays in view below the list, however the list is filtered: a
// search must never hide what is already in it, and paying is the one button
// on it.
import type { SupportedCurrency } from '~/composables/usePaymentApi'
import { priceInCurrency } from '~/composables/useShop'
import { MAX_BASKET_LINES } from '~/composables/useShopBasket'

defineProps<{
  total: number
  currency: SupportedCurrency
  lineCount: number
  full: boolean
  creating: boolean
  /** Why the last attempt to make an invoice failed, if it did. */
  failure: string
}>()

const emit = defineEmits<{ pay: [], clear: [] }>()
</script>

<template>
  <div class="sticky bottom-4 mt-4 rounded-2xl border border-default bg-default p-3 shadow-lg">
    <div class="flex items-baseline justify-between gap-3 text-sm">
      <span class="font-medium">{{ $t('shopMenu.total') }}</span>
      <span class="tabular-nums">{{ priceInCurrency(total, currency) }}</span>
    </div>

    <p
      v-if="full"
      class="mt-1 text-xs text-muted"
    >
      {{ $t('shopMenu.lineLimit', { max: MAX_BASKET_LINES }) }}
    </p>

    <UAlert
      v-if="failure"
      color="error"
      variant="subtle"
      icon="i-lucide-circle-alert"
      :title="$t('shopMenu.payFailureTitle')"
      :description="failure"
      class="mt-2"
    />

    <div class="mt-2 flex items-center gap-2">
      <UButton
        :label="$t('shopMenu.pay')"
        icon="i-lucide-qr-code"
        block
        size="lg"
        :loading="creating"
        :disabled="!lineCount || creating"
        @click="emit('pay')"
      />
      <UButton
        v-if="lineCount"
        :label="$t('shopMenu.clear')"
        color="neutral"
        variant="ghost"
        @click="emit('clear')"
      />
    </div>
  </div>
</template>
