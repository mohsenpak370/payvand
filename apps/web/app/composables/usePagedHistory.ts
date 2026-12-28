import type { Ref } from 'vue'
import { peekAccountCache, readThroughAccountCache } from '~/utils/accountCache'
import {
  HISTORY_CACHE,
  type HistoryTotals,
  type TransactionsPage,
  type TransactionsResponse,
  TRANSACTIONS_PAGE,
  addTransactionsPage,
  emptyTotals,
  isTransactionsPageSize
} from '~/utils/transactionsPage'

const PAGE_SIZE_STORAGE_KEY = 'payvand.tx-page-size.v1'

function storedPageSize(): number {
  try {
    if (typeof localStorage === 'undefined') return TRANSACTIONS_PAGE
    const stored = Number(localStorage.getItem(PAGE_SIZE_STORAGE_KEY))
    return isTransactionsPageSize(stored) ? stored : TRANSACTIONS_PAGE
  } catch {
    return TRANSACTIONS_PAGE
  }
}

interface PagedHistoryOptions {
  /** Whether there is a history to read: without a linked wallet there is none. */
  enabled: Readonly<Ref<boolean>>
  /** Reads one page. The offset is the number of rows already read. */
  fetchPage: (page: {
    limit: number
    offset: number
    scan: boolean
  }) => Promise<TransactionsPage>
  /** The sentence a failed read shows, in the words of the page it is on. */
  failureText: () => string
  /**
   * Names this history, so its first page is kept and drawn at once on the
   * next visit. Null keeps nothing.
   */
  cacheKey?: () => string | null
}

/**
 * One history read a page at a time. The profile's payments and one shop's
 * takings differ in their reader and their words, not in how they page: both
 * hold the rows read so far, the whole history's count and figures from the
 * first page, and one button that asks for the next page.
 */
export function usePagedHistory({ enabled, fetchPage, failureText, cacheKey }: PagedHistoryOptions) {
  const loading = ref(false)
  const loadingMore = ref(false)
  const failure = ref('')
  const moreFailure = ref('')
  /**
   * The feed answered nothing past the rows on screen. Either the history ends
   * there, or it is deeper than one read reaches; `truncated` tells them apart.
   */
  const exhausted = ref(false)
  /** How many rows one read asks for; the reader may change it. */
  const pageSize = ref(storedPageSize())

  /** Only the first page is kept, one per page size. */
  function firstPageKey(): string | null {
    const name = cacheKey?.()
    return name ? `${HISTORY_CACHE}${name}:${pageSize.value}` : null
  }

  function keptHistory(): TransactionsResponse | null {
    const key = enabled.value ? firstPageKey() : null
    const kept = key ? peekAccountCache<TransactionsPage>(key) : undefined
    return kept ? addTransactionsPage(null, kept) : null
  }

  const history = ref<TransactionsResponse | null>(keptHistory())
  /** The first-page read on its way, which a "load more" waits for. */
  let reloading: Promise<void> | null = null

  /** How many payments the whole history holds, as a plain number. */
  const total = computed(() => history.value?.total ?? 0)
  /** What the whole history adds up to, as plain values. */
  const totals = computed<HistoryTotals>(() => history.value?.totals ?? emptyTotals())

  /** Whether the feed holds rows this card has not asked for yet. */
  const hasMore = computed(() => {
    const current = history.value
    if (!current || exhausted.value) return false
    return current.items.length < current.total
  })

  /** The feed stopped at its deepest page while the count still says more. */
  const truncated = computed(() => Boolean(
    history.value
    && exhausted.value
    && history.value.items.length < history.value.total
  ))

  /**
   * The newest page, from the start. `scan` asks for the program scan as well:
   * only a scan can find a payment the API never wrote an invoice for.
   */
  function reload(scan = false): Promise<void> {
    const run = readFirstPage(scan).finally(() => {
      if (reloading === run) reloading = null
    })
    reloading = run
    return run
  }

  async function readFirstPage(scan: boolean) {
    if (!enabled.value) {
      history.value = null
      return
    }
    failure.value = ''
    moreFailure.value = ''
    exhausted.value = false
    loading.value = true
    try {
      const read = () => fetchPage({ limit: pageSize.value, offset: 0, scan })
      const key = firstPageKey()
      history.value = addTransactionsPage(
        null,
        key ? await readThroughAccountCache(key, read) : await read()
      )
    } catch (error) {
      failure.value = apiErrorMessage(error, failureText())
    } finally {
      loading.value = false
    }
  }

  /**
   * The next page, appended: the rows already read stay where they are, so
   * opening one of them still works after the list grows.
   */
  async function loadMore() {
    if (!history.value || loadingMore.value || exhausted.value) return
    loadingMore.value = true
    moreFailure.value = ''
    try {
      // Rows drawn from the last visit are about to be replaced, and the next
      // page has to follow the ones that replace them.
      await reloading
      const current = history.value
      if (!current || failure.value) return
      const next = await fetchPage({
        limit: pageSize.value,
        offset: current.items.length,
        scan: false
      })
      if (!next.items.length) {
        exhausted.value = true
        return
      }
      history.value = addTransactionsPage(current, next)
    } catch (error) {
      moreFailure.value = apiErrorMessage(error, failureText())
    } finally {
      loadingMore.value = false
    }
  }

  /**
   * A new page size reads the first page again at that size. The rows already
   * read cannot stay: the first read is the only one that carries the count and
   * the figures, and a shorter page has to end where the reader chose.
   */
  function setPageSize(size: number) {
    if (size === pageSize.value) return
    pageSize.value = size
    try {
      localStorage.setItem(PAGE_SIZE_STORAGE_KEY, String(size))
    } catch {
      // Private mode without storage: the chosen size still holds for this visit.
    }
    void reload()
  }

  return {
    history,
    loading,
    loadingMore,
    failure,
    moreFailure,
    total,
    totals,
    hasMore,
    truncated,
    pageSize,
    setPageSize,
    reload,
    loadMore
  }
}
