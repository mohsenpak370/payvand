// @vitest-environment happy-dom
import { computed, ref } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { type HistoryTotals, type MyTransaction, type TransactionsPage, TRANSACTIONS_PAGE } from '~/utils/transactionsPage'
import { clearAccountCache } from '~/utils/accountCache'
import { usePagedHistory } from './usePagedHistory'

/**
 * A history arrives one page at a time, and three things would be silent if
 * they broke: a page appended under the rows already read, a page that comes
 * back empty ending the list, and the count and the figures staying the ones
 * the first page carried. The last one matters most — the API reads them there
 * only, so a page that repeats them as null must not wipe them.
 */

function item(id: string): MyTransaction {
  return {
    id,
    direction: 'sent',
    counterparty: 'someone',
    currency: 'sol',
    amount: 1_000,
    decimals: 9,
    amount_lamports: 1_000,
    memo: '',
    name: '',
    description: '',
    status: 'settled',
    created_at_unix: 0,
    settled_at_unix: 0
  }
}

function coins(sol: number): HistoryTotals['received'] {
  return { sol, usdc: 0, eurc: 0 }
}

function page(overrides: Partial<TransactionsPage> = {}): TransactionsPage {
  return {
    wallet: 'wallet',
    items: [],
    total: 0,
    totals: null,
    cluster: 'devnet',
    ...overrides
  }
}

/** A history whose reader answers each page in turn, then stops being asked. */
function historyWith(pages: TransactionsPage[]) {
  const fetchPage = vi.fn()
  for (const next of pages) fetchPage.mockResolvedValueOnce(next)
  const enabled = ref(true)
  const history = usePagedHistory({
    enabled,
    failureText: () => 'failed',
    fetchPage
  })
  return { history, fetchPage }
}

beforeEach(() => {
  clearAccountCache()
  localStorage.clear()
  vi.stubGlobal('ref', ref)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('apiErrorMessage', (_error: unknown, fallback: string) => fallback)
})

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('usePagedHistory', () => {
  it('appends the next page under the rows already read', async () => {
    const { history, fetchPage } = historyWith([
      page({ items: [item('a'), item('b')], total: 4 }),
      page({ items: [item('c'), item('d')], total: null })
    ])

    await history.reload()
    await history.loadMore()

    expect(history.history.value?.items.map(row => row.id)).toEqual(['a', 'b', 'c', 'd'])
    expect(fetchPage).toHaveBeenNthCalledWith(1, {
      limit: TRANSACTIONS_PAGE,
      offset: 0,
      scan: false
    })
    expect(fetchPage).toHaveBeenNthCalledWith(2, {
      limit: TRANSACTIONS_PAGE,
      offset: 2,
      scan: false
    })
    expect(history.hasMore.value).toBe(false)
  })

  it('stops asking once a page comes back empty', async () => {
    const { history, fetchPage } = historyWith([
      page({ items: [item('a')], total: 3 }),
      page({ items: [], total: null })
    ])

    await history.reload()
    expect(history.hasMore.value).toBe(true)

    await history.loadMore()
    await history.loadMore()

    expect(fetchPage).toHaveBeenCalledTimes(2)
    expect(history.hasMore.value).toBe(false)
  })

  it('says the list is truncated when the feed ends before the count does', async () => {
    const { history } = historyWith([
      page({ items: [item('a'), item('b')], total: 5 }),
      page({ items: [], total: null })
    ])

    await history.reload()
    await history.loadMore()

    expect(history.truncated.value).toBe(true)
    expect(history.total.value).toBe(5)
    expect(history.history.value?.items).toHaveLength(2)
  })

  it('keeps the count and the figures the first page carried', async () => {
    const first = page({
      items: [item('a')],
      total: 7,
      totals: { received: coins(10_000), fees: coins(500), spent: coins(2_000) }
    })
    const { history } = historyWith([
      first,
      page({ items: [item('b')], total: null, totals: null })
    ])

    await history.reload()
    const figures = history.totals.value
    await history.loadMore()

    expect(history.total.value).toBe(7)
    expect(history.history.value?.total).toBe(7)
    expect(history.totals.value).toEqual(figures)
    expect(history.totals.value.received.sol).toBe(10_000)
    expect(history.history.value?.items).toHaveLength(2)
  })

  it('reads the first page again at the chosen size', async () => {
    const { history, fetchPage } = historyWith([
      page({ items: [item('a')], total: 3 }),
      page({ items: [item('b'), item('c')], total: 3 })
    ])

    await history.reload()
    history.setPageSize(25)
    await vi.waitFor(() => expect(fetchPage).toHaveBeenCalledTimes(2))

    expect(fetchPage).toHaveBeenLastCalledWith({ limit: 25, offset: 0, scan: false })
    expect(history.pageSize.value).toBe(25)
    expect(history.history.value?.items.map(row => row.id)).toEqual(['b', 'c'])
  })
})

describe('a history opened again', () => {
  const open = (fetchPage: ReturnType<typeof vi.fn>, wallet = 'w1') => usePagedHistory({
    enabled: ref(true),
    failureText: () => 'failed',
    fetchPage: fetchPage as never,
    cacheKey: () => `profile:${wallet}`
  })

  it('starts from the last first page, for that wallet only', async () => {
    const first = open(vi.fn()
      .mockResolvedValueOnce(page({ items: [item('a')], total: 2 }))
      .mockResolvedValueOnce(page({ items: [item('b')], total: null })))
    await first.reload()
    await first.loadMore()

    expect(open(vi.fn()).history.value?.items.map(row => row.id)).toEqual(['a'])
    expect(open(vi.fn(), 'w2').history.value).toBeNull()
  })

  it('loads more after the refresh, so the rows neither repeat nor vanish', async () => {
    await open(vi.fn().mockResolvedValueOnce(page({ items: [item('a')], total: 3 }))).reload()

    let answer!: (value: TransactionsPage) => void
    const fetchPage = vi.fn()
      .mockReturnValueOnce(new Promise<TransactionsPage>((resolve) => {
        answer = resolve
      }))
      .mockResolvedValueOnce(page({ items: [item('c')], total: null }))
    const again = open(fetchPage)
    const refresh = again.reload()
    const more = again.loadMore()
    answer(page({ items: [item('new'), item('a')], total: 3 }))
    await Promise.all([refresh, more])

    expect(again.history.value?.items.map(row => row.id)).toEqual(['new', 'a', 'c'])
    expect(fetchPage.mock.calls[1]![0].offset).toBe(2)
  })
})
