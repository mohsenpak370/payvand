<script setup lang="ts">
import { downloadBlob } from '~/utils/download'

// The payments this shop took. It is the profile's history narrowed to one
// shop, so it is read the same way and opens the same detail sheet; what
// differs is the words, and that a shop only ever receives.
const props = defineProps<{ shopId: string }>()

const { t } = useI18n()
const { user } = useAuth()
const shopApi = useShopApi()
// The figures above the list price in the money the seller reads prices in,
// the same preference the profile's totals follow.
const { currency: displayCurrency } = useCurrencyPreference()

const linkedWallet = computed(() => user.value?.wallet ?? null)

// The paging itself is the profile's, so both pages read a history one way.
// A shop only ever receives, so its reader has no scan to ask for.
const {
  history,
  loading,
  loadingMore,
  failure,
  moreFailure,
  totals,
  hasMore,
  truncated,
  pageSize,
  setPageSize,
  reload,
  loadMore
} = usePagedHistory({
  enabled: computed(() => Boolean(linkedWallet.value)),
  failureText: () => t('shopTransactions.loadError'),
  fetchPage: ({ limit, offset }) =>
    shopApi.transactions(props.shopId, { limit, offset })
})

// The export defaults to the current month: a bookkeeper opening it on the 3rd
// wants three days, not three years. The dates are `YYYY-MM-DD`, the one form
// both a date input and the API's query read.
const startOfMonth = new Date()
const exportFrom = ref(isoDay(new Date(Date.UTC(startOfMonth.getUTCFullYear(), startOfMonth.getUTCMonth(), 1))))
const exportTo = ref(isoDay(startOfMonth))
const exporting = ref(false)
const exportFailure = ref('')
const exportTruncated = ref(false)
const exportOpen = ref(false)

function isoDay(date: Date): string {
  return date.toISOString().slice(0, 10)
}

async function exportCsv() {
  if (exporting.value) return
  exporting.value = true
  exportFailure.value = ''
  exportTruncated.value = false
  try {
    const file = await shopApi.exportTransactions(props.shopId, {
      from: exportFrom.value,
      to: exportTo.value
    })
    exportTruncated.value = file.truncated
    // Saved under the name the API chose, which carries the shop's id.
    downloadBlob(file.blob, file.filename)
  } catch (error) {
    exportFailure.value = apiErrorMessage(error, t('shopTransactions.exportFailure'))
  } finally {
    exporting.value = false
  }
}

onMounted(() => reload())
// A new wallet means a new history: the shop's rows follow the linked one.
watch(linkedWallet, () => reload())
</script>

<template>
  <div class="flex flex-col gap-4">
    <!--
      What this shop has taken, before the rows it adds up: the profile shows
      the same card over its history. It waits for a linked wallet and for a
      read that worked, so the unlinked prompt and the error are not followed
      by a total that looks like a real zero.
    -->
    <ProfileFlowCard
      v-if="linkedWallet && !failure"
      :items="history?.items ?? []"
      :totals="totals"
      :display-currency="displayCurrency"
      :loading="loading"
      :figures="['received', 'net']"
      :title="$t('shopTransactions.flowTitle')"
      :description="$t('shopTransactions.flowDescription', { currency: displayCurrency.toUpperCase() })"
      :empty-text="$t('shopTransactions.flowEmpty')"
    />

    <!--
      The same payments as a file. It is the shop's own record, so it waits for
      the linked wallet like the list does, and the range is the only thing the
      seller has to pick.
    -->
    <UButton
      v-if="linkedWallet"
      :label="$t('shopTransactions.exportCsv')"
      icon="i-lucide-download"
      color="neutral"
      variant="outline"
      @click="exportOpen = true"
    />

    <UModal
      v-model:open="exportOpen"
      :title="$t('shopTransactions.exportCsv')"
    >
      <template #body>
        <div class="flex flex-wrap items-end gap-2">
          <UFormField
            :label="$t('shopTransactions.exportFrom')"
            size="sm"
          >
            <UInput
              v-model="exportFrom"
              type="date"
              class="w-40"
            />
          </UFormField>
          <UFormField
            :label="$t('shopTransactions.exportTo')"
            size="sm"
          >
            <UInput
              v-model="exportTo"
              type="date"
              class="w-40"
            />
          </UFormField>
        </div>
        <p
          v-if="exportFailure"
          class="text-xs text-error mt-2"
        >
          {{ exportFailure }}
        </p>
        <p
          v-else-if="exportTruncated"
          class="text-xs text-warning mt-2"
        >
          {{ $t('shopTransactions.exportTruncated', { max: 5000 }) }}
        </p>
      </template>
      <template #footer>
        <div class="flex w-full items-center justify-end gap-2">
          <UButton
            :label="t('common.cancel')"
            color="neutral"
            variant="ghost"
            @click="exportOpen = false"
          />
          <UButton
            :label="$t('shopTransactions.exportCsv')"
            icon="i-lucide-download"
            color="neutral"
            variant="outline"
            :loading="exporting"
            @click="exportCsv"
          />
        </div>
      </template>
    </UModal>

    <ProfileTransactionsCard
      :linked-wallet="linkedWallet"
      :transactions="history"
      :loading="loading"
      :failure="failure"
      :title="$t('shopTransactions.title')"
      :description="$t('shopTransactions.description')"
      :empty-text="$t('shopTransactions.empty')"
      :shop-filter="false"
      :has-more="hasMore"
      :loading-more="loadingMore"
      :more-failure="moreFailure"
      :truncated="truncated"
      :page-size="pageSize"
      @page-size="setPageSize"
      @refresh="reload"
      @load-more="loadMore"
    />
  </div>
</template>
