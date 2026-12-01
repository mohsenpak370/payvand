<script setup lang="ts">
// The stages the API can prove, for whoever runs the deployment. Its job is to
// answer "is the funnel empty, or is the analytics script blocked?" — so it
// reads the database, says which stages it cannot see, and shows every rate as
// a fraction rather than a percentage nobody can check.
//
// Every string is a literal key rather than a computed one: the i18n audit reads
// the source, so a label built at runtime is a string it cannot prove is used.
const { days, funnel, loading, failure, totals, load } = useAdminFunnel()

const ranges = [7, 30, 90] as const
</script>

<template>
  <UCard>
    <template #header>
      <div class="flex flex-wrap items-start justify-between gap-3">
        <div class="flex flex-col gap-1">
          <h2 class="text-base font-semibold">
            {{ $t('admin.funnelTitle') }}
          </h2>
          <p class="text-sm text-muted">
            {{ $t('admin.funnelHint') }}
          </p>
        </div>
        <div class="flex gap-2">
          <UButton
            v-for="range in ranges"
            :key="range"
            size="xs"
            :variant="days === range ? 'solid' : 'outline'"
            :label="$t(`admin.funnelDays${range}`)"
            :disabled="loading"
            @click="load(range)"
          />
        </div>
      </div>
    </template>

    <UAlert
      v-if="failure"
      color="error"
      variant="subtle"
      icon="i-lucide-triangle-alert"
      :title="failure"
      :actions="[{ label: $t('admin.funnelRetry'), onClick: () => load() }]"
    />

    <div
      v-else
      class="flex flex-col gap-5"
    >
      <div class="grid grid-cols-2 gap-4 md:grid-cols-4">
        <div class="flex flex-col gap-1">
          <span class="text-2xl font-semibold tabular-nums">{{ totals.invoices }}</span>
          <span class="text-sm text-muted">{{ $t('admin.funnelInvoices') }}</span>
          <span class="text-xs text-muted">
            {{ $t('admin.funnelShopInvoices', { count: totals.shopInvoices }) }}
          </span>
        </div>
        <div class="flex flex-col gap-1">
          <span class="text-2xl font-semibold tabular-nums">{{ totals.prepared }}</span>
          <span class="text-sm text-muted">{{ $t('admin.funnelPrepared') }}</span>
        </div>
        <div class="flex flex-col gap-1">
          <span class="text-2xl font-semibold tabular-nums">{{ totals.settled }}</span>
          <span class="text-sm text-muted">{{ $t('admin.funnelSettled') }}</span>
        </div>
        <div class="flex flex-col gap-1">
          <span class="text-2xl font-semibold tabular-nums">
            {{ totals.failed + totals.expired }}
          </span>
          <span class="text-sm text-muted">{{ $t('admin.funnelFailed') }}</span>
          <span class="text-xs text-muted">
            {{ $t('admin.funnelExpired', { count: totals.expired }) }}
          </span>
        </div>
      </div>

      <p
        v-if="!totals.invoices"
        class="text-sm text-muted"
      >
        {{ $t('admin.funnelEmpty') }}
      </p>

      <dl class="flex flex-wrap gap-x-6 gap-y-2 text-sm">
        <div class="flex gap-2">
          <dt class="text-muted">
            {{ $t('admin.funnelRatePrepared') }}
          </dt>
          <dd class="font-medium tabular-nums">
            {{ totals.prepared }}/{{ totals.invoices }}
          </dd>
        </div>
        <div class="flex gap-2">
          <dt class="text-muted">
            {{ $t('admin.funnelRateSettled') }}
          </dt>
          <dd class="font-medium tabular-nums">
            {{ totals.settled }}/{{ totals.prepared }}
          </dd>
        </div>
      </dl>

      <div class="flex flex-col gap-1">
        <span class="text-xs font-medium text-muted">
          {{ $t('admin.funnelBlindSpots') }}
        </span>
        <ul class="list-disc ps-5 text-xs text-muted">
          <li
            v-for="spot in funnel?.blind_spots ?? []"
            :key="spot"
          >
            {{ spot }}
          </li>
        </ul>
      </div>
    </div>
  </UCard>
</template>
