<script setup lang="ts">
import type { SupportedCurrency } from '~/composables/usePaymentApi'

/**
 * The first setup: a wallet is connected, but this currency has no allowance
 * yet. It is the same limit field as an existing allowance, plus the one
 * approval that creates it — the text explains what that approval does and why
 * the limit should start low.
 */
const amount = defineModel<string>({ required: true })

defineProps<{
  currency: SupportedCurrency
  placeholder: string
  /** A signature is already in flight. */
  busy: boolean
}>()

const emit = defineEmits<{ submit: [] }>()
</script>

<template>
  <BudgetLimitForm
    v-model="amount"
    :currency="currency"
    :placeholder="placeholder"
  />

  <UButton
    :label="$t('budget.enable')"
    icon="i-lucide-wallet"
    :loading="busy"
    @click="emit('submit')"
  />

  <p class="text-sm text-muted">
    {{ $t('budget.startSmall') }}
    <NuxtLink
      to="/learn/two-wallets"
      class="font-medium text-primary underline-offset-4 hover:underline"
    >
      {{ $t('budget.keepSmall.twoWallets') }}
    </NuxtLink>.
  </p>
</template>
