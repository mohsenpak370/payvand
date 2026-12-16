import type { TransactionsPage } from '~/utils/transactionsPage'

export interface MyTransactionsOptions {
  scan?: boolean
  limit?: number
  offset?: number
}

/** The signed-in account's payment history, one page per call. */
export function useMyTransactions() {
  const base = useRuntimeConfig().public.apiBase

  /**
   * This account's on-chain transactions, for its linked wallet.
   *
   * The server lists them from the invoices it recorded and asks the cluster
   * only whether each settled. `scan` asks for the full program scan as well —
   * the fallback that finds a code another client made, or a payment from an
   * allowance whose session key the API has no invoice for.
   */
  async function myTransactions(options: MyTransactionsOptions = {}): Promise<TransactionsPage> {
    const query = new URLSearchParams()
    if (options.scan) query.set('scan', '1')
    if (options.limit !== undefined) query.set('limit', String(options.limit))
    if (options.offset !== undefined) query.set('offset', String(options.offset))
    const suffix = query.toString() ? `?${query.toString()}` : ''
    return await $fetch<TransactionsPage>(`${base}/api/me/transactions${suffix}`, {
      headers: authHeaders()
    })
  }

  return { myTransactions }
}
