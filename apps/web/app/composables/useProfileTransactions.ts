import type { Ref } from 'vue'
import type { TransactionsPage } from '~/utils/transactionsPage'
import type { MyTransactionsOptions } from './useMyTransactions'
import { usePagedHistory } from './usePagedHistory'

interface UseProfileTransactionsOptions {
  /** The history follows the linked wallet, not whichever one is connected. */
  linkedWallet: Readonly<Ref<string | null>>
  myTransactions: (options?: MyTransactionsOptions) => Promise<TransactionsPage>
}

/**
 * The profile's own words around the shared history reader. The paging itself
 * lives in `usePagedHistory`, so a shop's page reads its payments the same way.
 */
export function useProfileTransactions({
  linkedWallet,
  myTransactions
}: UseProfileTransactionsOptions) {
  const { t } = useI18n()

  const history = usePagedHistory({
    enabled: computed(() => Boolean(linkedWallet.value)),
    failureText: () => t('profile.txFailure'),
    cacheKey: () => linkedWallet.value && `profile:${linkedWallet.value}`,
    // The profile's reader takes `scan`; a shop's has none to take.
    fetchPage: page => myTransactions(page)
  })

  onMounted(() => history.reload())

  return {
    transactions: history.history,
    txLoading: history.loading,
    txLoadingMore: history.loadingMore,
    txFailure: history.failure,
    txMoreFailure: history.moreFailure,
    txHasMore: history.hasMore,
    txTruncated: history.truncated,
    txPageSize: history.pageSize,
    setTxPageSize: history.setPageSize,
    txTotal: history.total,
    txTotals: history.totals,
    refreshTransactions: history.reload,
    loadMoreTransactions: history.loadMore
  }
}
