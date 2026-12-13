<script setup lang="ts">
/**
 * What one allowance signature costs in SOL, row by row: the pot top-up, the
 * session key's float, the account rent when it has to be made, and the
 * network fee. The rows come from `useBudget`'s `open*BudgetCost`, which reads
 * the float from `Config`; the fee row says when Payvand pays it instead.
 */
import type { BudgetOpenCost, OpenFeeReason } from '~/composables/useBudgetQuote'

const props = defineProps<{
  cost: BudgetOpenCost | null
  /** Why the network fee is the wallet's, when Payvand does not cover it. */
  feeReason?: OpenFeeReason
}>()

const rows = computed(
  () => (props.cost?.rows ?? []).filter(row => row.lamports > 0 || row.covered)
)
</script>

<template>
  <div
    v-if="cost"
    class="rounded-md border border-default p-3"
  >
    <p class="text-xs font-medium text-highlighted">
      {{ $t('budget.cost.title') }}
    </p>
    <dl class="mt-1 flex flex-col gap-0.5 text-xs text-muted tabular-nums">
      <div
        v-for="row in rows"
        :key="row.key"
        class="flex justify-between gap-4"
      >
        <dt>{{ $t(`budget.cost.${row.key}`) }}</dt>
        <dd v-if="row.covered">
          {{ $t('budget.cost.feeCovered') }}
        </dd>
        <dd v-else>
          {{ lamportsToSol(row.lamports) }} SOL
        </dd>
      </div>
    </dl>
    <p class="mt-1 flex justify-between gap-4 border-t border-default pt-1 text-xs font-medium text-default tabular-nums">
      <span>{{ $t('budget.cost.total') }}</span>
      <span>{{ lamportsToSol(cost.total) }} SOL</span>
    </p>
    <p
      v-if="feeReason"
      class="mt-1 text-xs text-muted"
    >
      {{ $t(`budget.cost.feeWhy.${feeReason}`) }}
    </p>
    <p class="mt-1 text-xs text-muted">
      {{ $t('budget.cost.note') }}
    </p>
  </div>
</template>
