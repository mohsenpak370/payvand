<script setup lang="ts">
import type { InvoiceCosts } from '~/utils/invoiceCost'
import { feeNote, splitLabels } from '~/utils/invoiceSplitNote'
import { lamportsToSolExact } from '~/composables/usePaymentApi'

/**
 * What a code pays its seller, on one line: the price minus the fee. The info
 * button opens the detail — the percentage, the flat for the permanent payment
 * record, and where the rent goes — because a seller wants the net at a glance
 * and the arithmetic only when they ask. Every number comes from
 * `useInvoiceCosts`, so both follow the policy on chain.
 */
const props = defineProps<{ costs: InvoiceCosts | null }>()

const labels = computed(() => splitLabels(props.costs))

/** The tooltip's fee line: its key and numbers follow the fee math. */
const note = computed(() => (props.costs ? feeNote(props.costs) : null))
</script>

<template>
  <div
    v-if="costs"
    class="flex items-center gap-1 text-xs text-muted"
  >
    <span>{{ $t('invoiceSplit.netReceive', { net: labels.net }) }}</span>
    <UPopover :ui="{ content: 'p-3 text-xs leading-relaxed max-w-xs' }">
      <UButton
        icon="i-lucide-info"
        color="neutral"
        variant="ghost"
        size="xs"
        class="-my-1"
        :aria-label="$t('invoiceSplit.detailsAria')"
      />
      <template #content>
        <div class="space-y-2">
          <p v-if="note">
            {{ $t(note.lineKey, note.params) }}
          </p>
          <p v-if="costs.recordFee > 0 && !costs.feeIsFloor">
            {{ $t('invoiceSplit.recordLine', { fee: labels.record }) }}
          </p>
          <p>
            {{ costs.currency === 'sol'
              ? $t('invoiceSplit.rentNote', { rent: lamportsToSolExact(costs.invoiceRent) })
              : $t('invoiceSplit.rentNoteToken') }}
          </p>
          <NuxtLink
            to="/learn/what-is-a-fee"
            class="inline-block underline underline-offset-2 hover:text-default transition-colors"
          >
            {{ $t('invoiceSplit.learnMore') }}
          </NuxtLink>
        </div>
      </template>
    </UPopover>
  </div>
</template>
