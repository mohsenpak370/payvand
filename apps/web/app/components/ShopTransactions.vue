<script setup lang="ts">
import type { TransactionsResponse } from '~/composables/useAuth'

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
