<script setup lang="ts">
import { currencySymbol, type SupportedCurrency } from '~/composables/usePaymentApi'

/**
 * What can be done with the allowance on screen: put the pot back to the
 * month's limit, save a new limit, or close it and reclaim the funds. The
 * buttons own nothing but the press — the amounts come from the allowance the
 * page is showing.
 *
 * When more than one currency has an allowance open, the same row also offers
 * to close them all. It asks once, then the page signs all closes in one
 * transaction.
 */
const props = defineProps<{
  currency: SupportedCurrency
  /** The month's ceiling, in base units: what a refill returns the pot to. */
  limit: number
  /** What a refill would add; 0 hides the button. */
  refillNeeded: number
  /** A signature is already in flight, so every one of these waits. */
  busy: boolean
  /** Every currency with an allowance open now. */
  openCurrencies?: SupportedCurrency[]
  /**
   * The installed iPhone app cannot sign a close, and the closing page needs a
   * signed-in browser the wallet's own browser is not. Closing stays on a
   * device with a wallet connection for now (plan 0030).
   */
  hideClose?: boolean
}>()

const emit = defineEmits<{ refill: [], save: [], close: [], closeAll: [] }>()

/** `Refill to 0.1 SOL` — the sum this refill would put the pot back to. */
const refillLabel = computed(() => budgetAmountLabel(props.currency, props.limit))

const openList = computed(() => props.openCurrencies ?? [])
const openCount = computed(() => openList.value.length)
const openSymbols = computed(() => openList.value.map(currencySymbol).join(', '))

/** One allowance closes on its own button; several also get the batch one. */
const showsCloseAll = computed(() => openCount.value > 1)

const confirmOpen = ref(false)
</script>

<template>
  <div class="flex flex-wrap gap-2">
    <UButton
      v-if="refillNeeded > 0"
      :label="$t('budget.refill', { amount: refillLabel })"
      icon="i-lucide-piggy-bank"
      :loading="busy"
      @click="emit('refill')"
    />
    <UButton
      :label="$t('budget.saveLimit')"
      icon="i-lucide-refresh-cw"
      :loading="busy"
      @click="emit('save')"
    />
    <UButton
      v-if="!hideClose"
      :label="$t('budget.closeBudget', { currency: currencySymbol(currency) })"
      color="error"
      variant="soft"
      icon="i-lucide-trash-2"
      :loading="busy"
      @click="emit('close')"
    />
    <UButton
      v-if="showsCloseAll && !hideClose"
      :label="$t('budget.closeAll', { count: openCount })"
      color="error"
      variant="outline"
      icon="i-lucide-trash"
      :disabled="busy"
      @click="confirmOpen = true"
    />
  </div>

  <UModal
    v-model:open="confirmOpen"
    :title="$t('budget.closeAllConfirm.title', { count: openCount })"
    :description="$t('budget.closeAllConfirm.body', { count: openCount, currencies: openSymbols })"
    :ui="{ footer: 'justify-end' }"
  >
    <template #footer>
      <UButton
        :label="$t('common.cancel')"
        color="neutral"
        variant="ghost"
        @click="confirmOpen = false"
      />
      <UButton
        :label="$t('budget.closeAllConfirm.confirm')"
        color="error"
        @click="confirmOpen = false; emit('closeAll')"
      />
    </template>
  </UModal>
</template>
