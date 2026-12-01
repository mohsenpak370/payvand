<script setup lang="ts">
import type { TransactionsResponse } from '~/composables/useAuth'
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

const transactions = ref<TransactionsResponse | null>(null)
const loading = ref(false)
const failure = ref('')

// The export defaults to the current month: a bookkeeper opening it on the 3rd
// wants three days, not three years. The dates are `YYYY-MM-DD`, the one form
// both a date input and the API's query read.
const startOfMonth = new Date()
const exportFrom = ref(isoDay(new Date(Date.UTC(startOfMonth.getUTCFullYear(), startOfMonth.getUTCMonth(), 1))))
const exportTo = ref(isoDay(startOfMonth))
const exporting = ref(false)
const exportFailure = ref('')
const exportTruncated = ref(false)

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

async function load() {
  // The history belongs to the linked wallet: without one the card says how
  // to link it, and there is nothing to ask the API.
  if (!linkedWallet.value) {
    transactions.value = null
    return
  }
  loading.value = true
  failure.value = ''
  try {
    transactions.value = await shopApi.transactions(props.shopId)
  } catch (error) {
    failure.value = apiErrorMessage(error, t('shopTransactions.loadError'))
  } finally {
    loading.value = false
  }
}

onMounted(load)
watch(linkedWallet, load)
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
      :items="transactions?.items ?? []"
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
    <div
      v-if="linkedWallet"
      class="flex flex-col gap-2 rounded-xl border border-default p-3"
    >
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
        <UButton
          :label="$t('shopTransactions.exportCsv')"
          icon="i-lucide-download"
          color="neutral"
          variant="outline"
          :loading="exporting"
          @click="exportCsv"
        />
      </div>
      <p
        v-if="exportFailure"
        class="text-xs text-error"
      >
        {{ exportFailure }}
      </p>
      <p
        v-else-if="exportTruncated"
        class="text-xs text-warning"
      >
        {{ $t('shopTransactions.exportTruncated', { max: 5000 }) }}
      </p>
    </div>

    <ProfileTransactionsCard
      :linked-wallet="linkedWallet"
      :transactions="transactions"
      :loading="loading"
      :failure="failure"
      :title="$t('shopTransactions.title')"
      :description="$t('shopTransactions.description')"
      :empty-text="$t('shopTransactions.empty')"
      :shop-filter="false"
      @refresh="load"
    />
  </div>
</template>
