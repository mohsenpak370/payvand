<script setup lang="ts">
import { type MyTransaction, type TransactionsResponse, TRANSACTIONS_PAGE, TRANSACTIONS_PAGE_SIZES } from '~/utils/transactionsPage'
import { useCurrencyPreference, useSolRates } from '~/composables/useFiat'
import { currencySymbol, formatTokenAmount } from '~/composables/usePaymentApi'
import type { TxCoin, TxSort } from '~/utils/profileTxFilter'
import { fiatSortValue, filterTransactions, sortTransactions } from '~/utils/profileTxFilter'
import { sellerProceedsOf } from '~/utils/profileTotals'
import { readStoredObject, writeStoredObject } from '~/utils/persistedJson'
import StarIcon from './StarIcon.vue'
import StarRating from './StarRating.vue'
import { MAX_SEARCH_LENGTH } from '~/utils/inputLimits'

/**
 * The wallet's payment history. The fetch lives in useProfileTransactions;
 * finding one payment is this card's own concern, so the search fields and the
 * derived list stay here next to the rows they filter.
 */
const props = defineProps<{
  linkedWallet: string | null
  transactions: TransactionsResponse | null
  loading: boolean
  failure: string
  /**
   * The words around the list, for a page that shows part of the history —
   * one shop's payments. The profile's own wording when left out.
   */
  title?: string
  description?: string
  emptyText?: string
  /**
   * Whether the "hide payments from shops" switch belongs here. False on a
   * shop's own page, where every row is that shop's and hiding them all is not
   * a choice worth offering.
   */
  shopFilter?: boolean
  /** Which saved filter set this card uses; the profile and each shop keep their own. */
  filterKey: string
  /** Whether the API holds rows this card has not asked for yet. */
  hasMore?: boolean
  /** A "load more" read is on its way. */
  loadingMore?: boolean
  /** Why the last "load more" failed, if it did. */
  moreFailure?: string
  /**
   * The feed stopped at the deepest page it reads while the count still says
   * there are more, so the header says which rows these are.
   */
  truncated?: boolean
  /** How many rows one read asks for; the reader picks it in the filters. */
  pageSize?: number
  /** Whether the CSV export is open. */
  exportOpen?: boolean
  /** Whether an export is in flight. */
  exporting?: boolean
  /** Why the last export failed, if it did. */
  exportFailure?: string
  /** Whether the last export was truncated by the server cap. */
  exportTruncated?: boolean
  /** Start of the export range. */
  exportFrom?: string
  /** End of the export range. */
  exportTo?: string
}>()

const emit = defineEmits<{
  'refresh': []
  'loadMore': []
  'pageSize': [number]
  'update:exportOpen': [boolean]
  'update:exportFrom': [string]
  'update:exportTo': [string]
  'export': []
}>()

const { t } = useI18n()

// The list runs long, but these rows are the record of what happened and who
// it happened with, so they start open and fold away by choice.
const txOpen = ref(true)

const exportModalOpen = computed({
  get: () => props.exportOpen === true,
  set: (open: boolean) => emit('update:exportOpen', open)
})

const exportFromModel = computed({
  get: () => props.exportFrom ?? '',
  set: (value: string) => emit('update:exportFrom', value)
})

const exportToModel = computed({
  get: () => props.exportTo ?? '',
  set: (value: string) => emit('update:exportTo', value)
})

// Filters survive a reload and a trip to another page. The profile and each
// shop have their own set, so one page's search does not narrow another's.
const filtersStorageKey = `payvand.tx-filters.v1.${props.filterKey}`
const storedFilters = readStoredObject(filtersStorageKey)
const storedSort = storedFilters?.sort
const storedCoin = storedFilters?.coin
const txQuery = ref(typeof storedFilters?.query === 'string' ? storedFilters.query : '')
const txFrom = ref(typeof storedFilters?.from === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(storedFilters.from) ? storedFilters.from : '')
const txTo = ref(typeof storedFilters?.to === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(storedFilters.to) ? storedFilters.to : '')
// The dates live in a popover next to the search field: they are the occasional
// filter, while the code is what someone reaches for every time.
const filtersOpen = ref(false)

// The order, the coin and whether shop payments are shown: the rest of that
// popover, beside the dates.
const txSort = ref<TxSort>(storedSort === 'amount-desc' || storedSort === 'amount-asc' ? storedSort : 'newest')
const txCoin = ref<TxCoin>(storedCoin === 'sol' || storedCoin === 'usdc' || storedCoin === 'eurc' ? storedCoin : 'all')
const hideShopPayments = ref(props.shopFilter !== false && storedFilters?.hideShopPayments === true)
watch([txQuery, txFrom, txTo, txSort, txCoin, hideShopPayments], () => {
  const isDefault = !txQuery.value
    && !txFrom.value
    && !txTo.value
    && txSort.value === 'newest'
    && txCoin.value === 'all'
    && !hideShopPayments.value
  writeStoredObject(filtersStorageKey, isDefault
    ? null
    : {
        query: txQuery.value,
        from: txFrom.value,
        to: txTo.value,
        sort: txSort.value,
        coin: txCoin.value,
        hideShopPayments: hideShopPayments.value
      })
})

// The page size is read, not filtered: choosing one reads the newest rows again
// at that size, so the list never mixes two lengths.
const pageSizeItems = TRANSACTIONS_PAGE_SIZES.map(size => ({ label: String(size), value: size }))
const pageSizeChoice = computed({
  get: () => props.pageSize ?? TRANSACTIONS_PAGE,
  set: (size: number) => emit('pageSize', size)
})

const sortItems = computed(() => [
  { label: t('profile.sortNewest'), value: 'newest' },
  { label: t('profile.sortAmountDesc'), value: 'amount-desc' },
  { label: t('profile.sortAmountAsc'), value: 'amount-asc' }
])

const coinItems = computed(() => [
  { label: t('profile.coinAll'), value: 'all' },
  ...(['sol', 'usdc', 'eurc'] as const).map(coin => ({ label: currencySymbol(coin), value: coin }))
])

// One payment, opened over the list. Everything shown here is what the row
// already knows plus the fee, which is quoted from the same arithmetic the
// checkout uses rather than stored per payment.
const selected = ref<MyTransaction | null>(null)
const detailFee = ref<string | null>(null)
const { estimateInvoiceCosts } = useInvoiceCosts()
const { refund, refunding, failure: refundFailure } = useRefund()

const detailOpen = computed({
  get: () => selected.value !== null,
  set: (open: boolean) => {
    if (!open) {
      selected.value = null
      refundFailure.value = ''
      ratingFailure.value = ''
    }
  }
})

/**
 * The buyer's stars for a shop payment: one settled payment rates its shop
 * once, and a later save changes that rating. `ratedOverrides` keeps what this
 * card saved so reopening the modal shows it without rereading the history.
 */
const selectedRating = ref<number | null>(null)
const ratingSaving = ref(false)
const ratingSaved = ref(false)
const ratingFailure = ref('')
const ratedOverrides = ref<Record<string, number>>({})

/** Only the buyer of a settled shop payment may rate the shop. */
function isRateable(item: MyTransaction): boolean {
  return Boolean(
    item.from_shop
    && item.shop_id
    && item.direction === 'sent'
    && (item.status === 'settled' || item.status === 'refunded')
  )
}

const canRate = computed(() => selected.value !== null && isRateable(selected.value))

/** The stars this payment has: the ones just given, or the ones it came with. */
function ratingOf(item: MyTransaction): number | null {
  return ratedOverrides.value[item.id] ?? item.rating ?? null
}

/**
 * What a row says the payment was for: its name, or the best of what it has.
 * The second line is whatever is left to add — the description, else the memo —
 * and never repeats the first, since a shop's memo is often its name.
 */
function rowText(item: MyTransaction): { title: string, detail: string } {
  const texts = [item.name, item.description, item.memo].map(text => text.trim()).filter(Boolean)
  const title = texts[0]
    ?? (item.direction === 'received' ? t('profile.paymentReceived') : t('profile.paymentSent'))
  return { title, detail: texts.find(text => text !== title) ?? '' }
}

/** A row's button names itself, so its stars have to be in that name too. */
function rowLabel(item: MyTransaction): string {
  const parts = [t('profile.detailTitle'), rowText(item).title, referenceCode(item.id)]
  if (isRateable(item)) {
    const stars = ratingOf(item)
    parts.push(stars === null ? t('shopRating.notRated') : t('shopRating.rated', { rating: stars }))
  }
  return parts.join(' · ')
}

async function submitRating() {
  const item = selected.value
  if (!item || !item.shop_id || selectedRating.value === null || ratingSaving.value) return
  ratingSaving.value = true
  ratingFailure.value = ''
  try {
    // Use the rating value at send time, in case the stars changed mid-request.
    const stars = selectedRating.value
    await useShopApi().rateShop(item.shop_id, { invoice: item.id, rating: stars })
    ratedOverrides.value = { ...ratedOverrides.value, [item.id]: stars }
    ratingSaved.value = true
  } catch (error) {
    ratingFailure.value = apiErrorMessage(error, t('shopRating.failure'))
  } finally {
    ratingSaving.value = false
  }
}

/**
 * What is still left to refund, in the payment's base units. A partial refund
 * keeps the payment settled so the remaining part can be returned too.
 */
const remainingToRefund = computed(() => {
  const item = selected.value
  if (!item) return 0
  return Math.max(0, item.amount - (item.refunded_amount ?? 0))
})

/**
 * The Refund button belongs only to a shop's own settled received payment, on
 * the shop's linked wallet, until the whole price is back with the buyer.
 */
const canRefund = computed(() => {
  const item = selected.value
  return Boolean(
    item
    && item.from_shop
    && item.shop_id
    && item.direction === 'received'
    && item.status === 'settled'
    && props.linkedWallet
    && remainingToRefund.value > 0
  )
})

async function startRefund() {
  const item = selected.value
  if (!item || !item.shop_id || !props.linkedWallet) return
  const result = await refund(item, props.linkedWallet, props.transactions?.cluster ?? '')
  if (!result) return
  if (selected.value?.id === item.id) {
    selected.value = {
      ...item,
      status: result.remaining === 0 ? 'refunded' : 'settled',
      refunded_amount: result.refunded,
      refunded_at_unix: result.refunded_at_unix
    }
  }
  emit('refresh')
}

async function openDetail(item: MyTransaction) {
  selected.value = item
  detailFee.value = null
  refundFailure.value = ''
  selectedRating.value = ratingOf(item)
  ratingSaved.value = false
  ratingFailure.value = ''
  const unit = currencySymbol(item.currency)
  // The fee the program logged when this payment settled is the only exact
  // figure: a relayer-paid settle and one a wallet or an allowance paid itself
  // charge the seller a signature's network fee apart, and a re-quote can only
  // assume one of them (`docs/payment-costs.md`).
  if (item.fee !== null && item.fee !== undefined) {
    detailFee.value = `${formatTokenAmount(item.fee, item.decimals)} ${unit}`
    return
  }
  try {
    const mint = item.currency === 'sol'
      ? undefined
      : (mintForCurrency(item.currency, props.transactions?.cluster ?? '') ?? undefined)
    // A settlement stored before its fee was kept: re-quoted at today's policy
    // and the relayer's two signatures, and marked as the estimate it is. The
    // row's own cluster: a payment listed from another one carries that
    // cluster's fee, not this page's.
    const quote = await estimateInvoiceCosts(item.amount, item.currency, {
      mint,
      cluster: props.transactions?.cluster ?? undefined
    })
    // The list may have moved on while the quote read the chain.
    if (selected.value?.id === item.id) {
      detailFee.value = `≈ ${formatTokenAmount(quote.fee, item.decimals)} ${unit}`
    }
  } catch {
    detailFee.value = null
  }
}

/** Every line of the detail sheet, in the order a receipt reads. */
const detailRows = computed(() => {
  const item = selected.value
  if (!item) return []
  const rows: { label: string, value: string, mono?: boolean }[] = []
  if (item.name) rows.push({ label: t('profile.detailName'), value: item.name })
  if (item.description) rows.push({ label: t('profile.detailDescription'), value: item.description })
  if (item.memo) rows.push({ label: t('profile.detailMemo'), value: item.memo })
  rows.push({
    label: t('profile.detailAmount'),
    value: `${item.direction === 'received' ? '+' : '−'}${formatTokenAmount(item.amount, item.decimals)} ${currencySymbol(item.currency)}`
  })
  rows.push({ label: t('profile.detailFee'), value: detailFee.value ?? '—' })
  if ((item.refunded_amount ?? 0) > 0) {
    rows.push({
      label: t('profile.detailRefunded'),
      value: `${formatTokenAmount(item.refunded_amount ?? 0, item.decimals)} ${currencySymbol(item.currency)}`
    })
    if (item.refunded_at_unix) {
      rows.push({ label: t('profile.detailRefundedAt'), value: formatDate(item.refunded_at_unix) })
    }
  }
  // What the seller kept, on a payment this wallet received: the price minus
  // the fee and the receipt's rent, as the settlement logged it. A buyer's own
  // payment has nothing on this side of it.
  if (item.direction === 'received') {
    rows.push({
      label: t('profile.detailProceeds'),
      value: `${formatTokenAmount(sellerProceedsOf(item), item.decimals)} ${currencySymbol(item.currency)}`
    })
  }
  // Both are wallet addresses: one unbroken base58 string, so they carry the
  // same `mono` treatment as the reference code and break anywhere rather than
  // running off the side of the modal on a phone.
  rows.push({
    label: t('profile.detailPayer'),
    mono: true,
    value: item.direction === 'received'
      ? item.counterparty
      : (props.linkedWallet ?? item.counterparty)
  })
  rows.push({
    label: t('profile.detailPayee'),
    mono: true,
    value: item.direction === 'received'
      ? (props.linkedWallet ?? item.counterparty)
      : item.counterparty
  })
  if (item.settled_at_unix) {
    rows.push({ label: t('profile.detailDate'), value: formatDate(item.settled_at_unix) })
    rows.push({ label: t('profile.detailCreated'), value: formatDate(item.created_at_unix) })
  } else {
    rows.push({ label: t('profile.detailCreated'), value: formatDate(item.created_at_unix) })
  }
  rows.push({ label: t('profile.detailReference'), value: item.id, mono: true })
  return rows
})

/**
 * The receipt lines, priced in the currency this payment was actually made in.
 * Each line is stored as a unit price in lamports — the unit the invoice is
 * priced in — so a token payment scales every line by the share the paid amount
 * represents, the same arithmetic the checkout shows the buyer.
 */
const detailItems = computed(() => {
  const item = selected.value
  const lines = item?.items ?? []
  if (!item || !lines.length) return []
  const total = lines.reduce((sum, line) => sum + line.amount_lamports * line.quantity, 0)
  const share = total ? item.amount / total : 1
  return lines.map(line => ({
    label: `${line.quantity} × ${line.name}`,
    value: `${formatTokenAmount(Math.round(line.amount_lamports * line.quantity * share), item.decimals)} ${currencySymbol(item.currency)}`
  }))
})

/** The day input as unix seconds, at the start or the end of that day. */
function dayBound(date: string, end: boolean): number | null {
  if (!date) return null
  const at = new Date(`${date}T00:00:00`)
  if (Number.isNaN(at.getTime())) return null
  return Math.floor(at.getTime() / 1000) + (end ? 86_399 : 0)
}

const dateFiltersActive = computed(() => Boolean(txFrom.value || txTo.value))

/** Anything narrowing the list: what makes the count say "of" rather than the total. */
const txFiltering = computed(() =>
  Boolean(txQuery.value.trim())
  || dateFiltersActive.value
  || txCoin.value !== 'all'
  || hideShopPayments.value
)

/**
 * Anything set in the popover, sorting included: what turns the button primary
 * and what its reset clears. The search field is not one of them — it is on
 * screen, and it has its own clear.
 */
const filtersActive = computed(() =>
  dateFiltersActive.value
  || txCoin.value !== 'all'
  || hideShopPayments.value
  || txSort.value !== 'newest'
)

const rates = useSolRates()
const { currency: displayCurrency } = useCurrencyPreference()

/**
 * Ordering a SOL payment against a USDC one needs a single unit, and the money
 * the person reads prices in is the one the totals card above already uses.
 */
const amountOf = computed(() => fiatSortValue(rates.value, displayCurrency.value))

const filteredTransactions = computed(() => sortTransactions(
  filterTransactions(props.transactions?.items ?? [], {
    query: txQuery.value,
    from: dayBound(txFrom.value, false),
    to: dayBound(txTo.value, true),
    coin: txCoin.value,
    hideShopPayments: hideShopPayments.value
  }),
  txSort.value,
  amountOf.value
))

/** Everything in the popover back to its default; the search field is its own. */
function resetFilters() {
  txFrom.value = ''
  txTo.value = ''
  txCoin.value = 'all'
  hideShopPayments.value = false
  txSort.value = 'newest'
}

function clearTxFilters() {
  txQuery.value = ''
  resetFilters()
}

function statusColor(status: string): 'success' | 'warning' | 'neutral' | 'info' {
  if (status === 'settled') return 'success'
  if (status === 'refunded') return 'info'
  return status === 'pending' || status === 'missing' ? 'warning' : 'neutral'
}

/** "1 payment" / "2 payments", in whatever forms the locale defines. */
function paymentCount(count: number, shown?: number) {
  const cluster = networkLabel(props.transactions?.cluster ?? '')
  if (props.truncated) {
    return t('profile.txCountTruncated', {
      shown: props.transactions?.items.length ?? 0,
      total: count,
      cluster
    }, count)
  }
  return shown === undefined
    ? t('profile.txCount', { count, cluster }, count)
    : t('profile.txCountFiltered', { shown, total: count, cluster }, count)
}
</script>

<template>
  <UCard class="min-w-0">
    <template #header>
      <div class="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between sm:gap-3">
        <div class="min-w-0">
          <h2 class="text-base font-semibold whitespace-nowrap">
            {{ title ?? $t('profile.txTitle') }}
          </h2>
          <p class="text-sm text-muted">
            {{
              transactions
                ? paymentCount(transactions.total, txFiltering ? filteredTransactions.length : undefined)
                : (description ?? $t('profile.txDescription'))
            }}
          </p>
        </div>
        <div
          v-if="linkedWallet"
          class="flex shrink-0 flex-wrap items-center justify-end gap-2"
        >
          <!--
            Folding the list lives beside Refresh rather than under Load more:
            it belongs to the card's header, and hiding the list hides the
            pages below it too.
          -->
          <UButton
            v-if="transactions && transactions.items.length"
            :icon="txOpen ? 'i-lucide-chevron-up' : 'i-lucide-chevron-down'"
            :label="txOpen
              ? $t('profile.hide')
              : $t('profile.showPayments', { count: transactions.items.length }, transactions.items.length)"
            color="neutral"
            variant="soft"
            size="sm"
            :aria-expanded="txOpen"
            @click="txOpen = !txOpen"
          />
          <UButton
            icon="i-lucide-refresh-cw"
            :label="$t('profile.refresh')"
            color="neutral"
            variant="soft"
            size="sm"
            :loading="loading"
            @click="emit('refresh')"
          />
          <UButton
            v-if="exportOpen != null"
            icon="i-lucide-download"
            :label="$t('shopTransactions.exportCsv')"
            color="neutral"
            variant="outline"
            size="sm"
            @click="emit('update:exportOpen', true)"
          />
        </div>
      </div>
    </template>

    <div class="flex flex-col gap-3">
      <!--
        Finding one payment: the code the customer read out, or the days it
        could have happened on. Both sides of a payment show the same code,
        so the payer can read theirs to whoever took the money.
      -->
      <div
        v-if="transactions && transactions.items.length"
        class="flex items-end gap-2"
      >
        <UFormField
          :label="$t('profile.referenceCodeLabel')"
          class="min-w-0 flex-1"
        >
          <UInput
            v-model="txQuery"
            :maxlength="MAX_SEARCH_LENGTH"
            icon="i-lucide-search"
            :placeholder="$t('profile.referencePlaceholder')"
            class="w-full"
            spellcheck="false"
            autocapitalize="characters"
          />
        </UFormField>

        <!--
          The narrowing and the ordering sit one click away instead of taking a
          row of their own: the code is the daily filter, this is the exception.
          An icon rather than a word, because the row already holds a labelled
          field and a clear button. It turns primary while something is set, so
          an empty result never hides the reason for it.
        -->
        <UPopover v-model:open="filtersOpen">
          <UButton
            icon="i-lucide-sliders-horizontal"
            :color="filtersActive ? 'primary' : 'neutral'"
            variant="soft"
            :aria-label="$t('profile.filters')"
            :title="$t('profile.filters')"
          />
          <template #content>
            <div class="flex w-72 flex-col gap-3 p-4">
              <UFormField :label="$t('profile.pageSize')">
                <USelect
                  v-model="pageSizeChoice"
                  :items="pageSizeItems"
                  class="w-full"
                />
              </UFormField>
              <UFormField :label="$t('profile.sort')">
                <USelect
                  v-model="txSort"
                  :items="sortItems"
                  class="w-full"
                />
              </UFormField>
              <UFormField :label="$t('profile.coin')">
                <USelect
                  v-model="txCoin"
                  :items="coinItems"
                  class="w-full"
                />
              </UFormField>
              <UFormField
                v-if="shopFilter !== false"
                :label="$t('profile.hideShopPayments')"
              >
                <USwitch v-model="hideShopPayments" />
              </UFormField>
              <UFormField :label="$t('profile.from')">
                <UInput
                  v-model="txFrom"
                  type="date"
                  class="w-full"
                />
              </UFormField>
              <UFormField :label="$t('profile.to')">
                <UInput
                  v-model="txTo"
                  type="date"
                  class="w-full"
                />
              </UFormField>
              <div class="flex items-center justify-between gap-2">
                <UButton
                  :label="$t('profile.resetFilters')"
                  color="neutral"
                  variant="ghost"
                  size="sm"
                  :disabled="!filtersActive"
                  @click="resetFilters"
                />
                <UButton
                  :label="$t('common.done')"
                  size="sm"
                  @click="filtersOpen = false"
                />
              </div>
            </div>
          </template>
        </UPopover>

        <UButton
          v-if="txFiltering"
          :label="$t('common.clear')"
          icon="i-lucide-x"
          color="neutral"
          variant="ghost"
          size="sm"
          class="shrink-0"
          @click="clearTxFilters"
        />
      </div>

      <div
        v-if="!linkedWallet"
        class="flex flex-col items-start gap-3 rounded-xl border border-dashed border-default p-4"
      >
        <span class="font-medium">{{ $t('profile.linkToSeeTx') }}</span>
        <p class="text-sm text-muted">
          {{ $t('profile.linkToSeeTxBody') }}
        </p>
      </div>

      <UAlert
        v-else-if="failure"
        color="error"
        variant="subtle"
        icon="i-lucide-circle-alert"
        :title="$t('profile.txErrorTitle')"
        :description="failure"
      />

      <p
        v-else-if="loading && !transactions"
        class="py-4 text-center text-sm text-muted"
      >
        {{ $t('profile.txLoading') }}
      </p>

      <p
        v-else-if="transactions && transactions.items.length === 0"
        class="py-4 text-center text-sm text-muted"
      >
        {{ emptyText ?? $t('profile.txEmpty') }}
      </p>

      <p
        v-else-if="txOpen && txFiltering && !filteredTransactions.length"
        class="py-4 text-center text-sm text-muted"
      >
        {{ $t('profile.txNoMatch') }}
      </p>

      <ul
        v-else-if="transactions && txOpen"
        class="flex flex-col divide-y divide-default"
      >
        <!--
          `min-w-0` lets the row shrink below its text's full width: the
          text is truncated, but its nowrap lines would otherwise set this
          flex item's automatic minimum and widen the whole card.
        -->
        <li
          v-for="item in filteredTransactions"
          :key="item.id"
          class="min-w-0"
        >
          <!-- The row opens the whole payment: what it was for, what it cost
               and who it was between. -->
          <button
            type="button"
            class="-mx-2 flex w-[calc(100%+1rem)] min-w-0 items-center gap-3 rounded-xl px-2 py-2 text-start transition-colors hover:bg-elevated/60"
            :aria-label="rowLabel(item)"
            @click="openDetail(item)"
          >
            <UIcon
              :name="item.direction === 'received' ? 'i-lucide-arrow-down-left' : 'i-lucide-arrow-up-right'"
              :class="item.direction === 'received' ? 'text-success size-5' : 'text-error size-5'"
              class="shrink-0"
            />
            <div class="min-w-0 flex-1">
              <p class="truncate text-sm">
                {{ rowText(item).title }}
              </p>
              <p
                v-if="rowText(item).detail"
                class="truncate text-xs text-muted"
              >
                {{ rowText(item).detail }}
              </p>
              <!-- The code first: it is the part a customer reads out and
                 the part a seller searches for, so it has to be legible. -->
              <p class="truncate text-xs text-muted">
                <span class="font-mono tracking-wider text-default">{{ referenceCode(item.id) }}</span>
                · {{ formatDate(item.settled_at_unix || item.created_at_unix) }}
                · {{ item.direction === 'received' ? $t('profile.directionFrom') : $t('profile.directionTo') }}
                {{ shorten(item.counterparty) }}
              </p>
            </div>
            <div class="flex shrink-0 flex-col items-end gap-1">
              <span class="text-sm font-medium">
                {{ item.direction === 'received' ? '+' : '−' }}{{ formatTokenAmount(item.amount, item.decimals) }} {{ currencySymbol(item.currency) }}
              </span>
              <div class="flex flex-wrap items-center justify-end gap-1">
                <!-- Only a payment this buyer may rate says anything here. -->
                <template v-if="isRateable(item)">
                  <span
                    v-if="ratingOf(item) !== null"
                    class="inline-flex items-center gap-0.5 text-xs font-medium tabular-nums"
                    :title="$t('shopRating.rated', { rating: ratingOf(item) })"
                  >
                    <StarIcon class="size-3.5" />
                    {{ ratingOf(item) }}
                  </span>
                  <UBadge
                    v-else
                    color="neutral"
                    variant="outline"
                    size="xs"
                  >
                    {{ $t('shopRating.notRated') }}
                  </UBadge>
                </template>
                <UBadge
                  :color="statusColor(item.status)"
                  variant="subtle"
                  size="xs"
                >
                  {{ statusLabel(item.status) }}
                </UBadge>
              </div>
            </div>
          </button>
        </li>
      </ul>

      <!-- The rest of the history: the API answers one page at a time, so a
           long record arrives in the order it happened, not all at once. -->
      <p
        v-if="txOpen && moreFailure"
        class="text-xs text-error"
      >
        {{ moreFailure }}
      </p>

      <UButton
        v-if="txOpen && hasMore"
        :label="$t('profile.loadMore')"
        icon="i-lucide-chevron-down"
        color="neutral"
        variant="outline"
        block
        :loading="loadingMore"
        @click="emit('loadMore')"
      />
    </div>

    <UModal
      v-model:open="detailOpen"
      :title="$t('profile.detailTitle')"
      :description="selected ? referenceCode(selected.id) : undefined"
    >
      <template #body>
        <div
          v-if="selected"
          class="flex flex-col gap-4"
        >
          <div class="flex items-center justify-between gap-3">
            <span class="text-sm text-muted">{{ $t('profile.detailStatus') }}</span>
            <UBadge
              :color="statusColor(selected.status)"
              variant="subtle"
              size="sm"
            >
              {{ statusLabel(selected.status) }}
            </UBadge>
          </div>

          <dl class="flex flex-col divide-y divide-default rounded-xl border border-default">
            <div
              v-for="row in detailRows"
              :key="row.label"
              class="flex items-baseline justify-between gap-3 px-3 py-2 text-sm"
            >
              <dt class="shrink-0 text-muted">
                {{ row.label }}
              </dt>
              <dd
                class="min-w-0 text-end"
                :class="row.mono ? 'break-all font-mono text-xs' : ''"
              >
                {{ row.value }}
              </dd>
            </div>
          </dl>

          <!--
            What the code was made of, for one priced from the seller's shop:
            each product with the quantity and what it cost, in the currency
            this payment was made in.
          -->
          <div
            v-if="detailItems.length"
            class="rounded-xl border border-default"
          >
            <p class="border-b border-default px-3 py-2 text-xs font-medium text-muted">
              {{ $t('profile.detailItems') }}
            </p>
            <ul class="divide-y divide-default">
              <li
                v-for="line in detailItems"
                :key="line.label"
                class="flex items-baseline justify-between gap-3 px-3 py-2 text-sm"
              >
                <span class="min-w-0 truncate">{{ line.label }}</span>
                <span class="shrink-0 tabular-nums">{{ line.value }}</span>
              </li>
            </ul>
          </div>

          <!-- A buyer's stars for the shop they paid, here or right after the
               payment on the shop's own page. -->
          <div
            v-if="canRate"
            class="rounded-xl border border-default p-3"
          >
            <p class="text-sm font-medium">
              {{ $t('shopRating.title') }}
            </p>
            <p
              v-if="ratingSaved"
              class="mt-1 flex items-center gap-1.5 text-sm"
            >
              <UIcon
                name="i-lucide-check"
                class="size-4 text-success"
              />
              {{ $t('shopRating.thanks') }}
            </p>
            <div
              v-else
              class="mt-2 flex flex-col gap-2"
            >
              <div class="flex flex-wrap items-center gap-2">
                <StarRating
                  v-model="selectedRating"
                  :disabled="ratingSaving"
                />
                <UButton
                  type="button"
                  :label="$t('shopRating.submit')"
                  size="sm"
                  :loading="ratingSaving"
                  :disabled="selectedRating === null"
                  @click="submitRating"
                />
              </div>
              <p
                v-if="ratingFailure"
                class="text-xs text-error"
              >
                {{ ratingFailure }}
              </p>
            </div>
          </div>

          <p class="text-xs text-muted">
            {{ $t('profile.detailFeeNote') }}
          </p>

          <p
            v-if="canRefund"
            class="text-xs text-muted"
          >
            {{ $t('profile.refundNote', { amount: `${formatTokenAmount(remainingToRefund, selected.decimals)} ${currencySymbol(selected.currency)}` }) }}
          </p>
          <p
            v-if="refundFailure"
            class="text-xs text-error"
          >
            {{ refundFailure }}
          </p>
        </div>
      </template>

      <template #footer>
        <div class="flex w-full items-center justify-end gap-2">
          <UButton
            v-if="canRefund"
            :label="$t('profile.refund')"
            icon="i-lucide-undo-2"
            color="error"
            variant="soft"
            :loading="refunding"
            @click="startRefund"
          />
          <UButton
            :label="$t('profile.detailClose')"
            @click="detailOpen = false"
          />
        </div>
      </template>
    </UModal>

    <UModal
      v-model:open="exportModalOpen"
      :title="$t('shopTransactions.exportCsv')"
    >
      <template #body>
        <div class="flex flex-wrap items-end gap-2">
          <UFormField
            :label="$t('shopTransactions.exportFrom')"
            size="sm"
          >
            <UInput
              v-model="exportFromModel"
              type="date"
              class="w-40"
            />
          </UFormField>
          <UFormField
            :label="$t('shopTransactions.exportTo')"
            size="sm"
          >
            <UInput
              v-model="exportToModel"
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
            :label="$t('common.cancel')"
            color="neutral"
            variant="ghost"
            @click="exportModalOpen = false"
          />
          <UButton
            :label="$t('shopTransactions.exportCsv')"
            icon="i-lucide-download"
            color="neutral"
            variant="outline"
            :loading="exporting"
            @click="emit('export')"
          />
        </div>
      </template>
    </UModal>
  </UCard>
</template>
