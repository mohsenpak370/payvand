<script setup lang="ts">
import type { TransactionsResponse } from '~/composables/useAuth'
import { currencySymbol, formatTokenAmount } from '~/composables/usePaymentApi'
import { FLOW_CURRENCIES, summarizeFlow } from '~/utils/profileTotals'

// The payments this shop took. It is the profile's history narrowed to one
// shop, so it is read the same way and opens the same detail sheet; what
// differs is the words, and that a shop only ever receives.
const props = defineProps<{ shopId: string }>()

const { t } = useI18n()
const { user } = useAuth()
const shopApi = useShopApi()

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

/**
 * What the settled payments on this page add up to, coin by coin. Only the
 * coins, not a fiat figure: a shop is priced in one of them, and the seller
 * reads the takings in the money they charge.
 */
const summary = computed(() => {
  const items = transactions.value?.items ?? []
  const received = summarizeFlow(items, null, 'usd').received.coins
  const lines = FLOW_CURRENCIES.filter(currency => received[currency] > 0).map(currency =>
    currency === 'sol'
      ? `${lamportsToSol(received.sol)} SOL`
      : `${formatTokenAmount(received[currency], 6)} ${currencySymbol(currency)}`
  )
  return lines.length ? t('shopTransactions.received', { amounts: lines.join(' · ') }) : undefined
})
</script>

<template>
  <ProfileTransactionsCard
    :linked-wallet="linkedWallet"
    :transactions="transactions"
    :loading="loading"
    :failure="failure"
    :title="$t('shopTransactions.title')"
    :description="$t('shopTransactions.description')"
    :empty-text="$t('shopTransactions.empty')"
    :summary="summary"
    :shop-filter="false"
    @refresh="load"
  />
</template>
