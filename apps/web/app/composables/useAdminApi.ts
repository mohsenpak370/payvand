export interface AdminStats {
  users: number
  active_sessions: number
  discount_codes: number
  pending_resets: number
}

export interface AdminUser {
  id: string
  email: string
  wallet: string | null
  created_at: number
  sessions: number
  codes: number
}

export interface UserPage {
  items: AdminUser[]
  total: number
  limit: number
  offset: number
}

export interface AdminPayment {
  id: string
  seller: string
  amount_lamports: number
  memo: string
  status: 'pending' | 'settled' | 'missing'
  settled_by: string | null
  created_at_unix: number
  settled_at_unix: number
}

export interface PaymentsPage {
  items: AdminPayment[]
  total: number
  cluster: string
  endpoint: string
}

/** One seller who asked to be told when Payvand can take real money. */
export interface WaitlistEntry {
  email: string
  created_at_unix: number
}

export interface WaitlistPage {
  items: WaitlistEntry[]
  total: number
}

/** Which deployment account a chain row describes. */
export type ChainAccountKey = 'program' | 'program_data' | 'config' | 'treasury' | 'faucet' | 'sponsor'

/** One account the deployment depends on, read live from the cluster. */
export interface ChainAccount {
  key: ChainAccountKey
  address: string
  exists: boolean
  lamports: number
  data_len: number
  /** What the account must hold to stay rent-exempt at its current size. */
  rent_exempt_lamports: number
  owner: string | null
  executable: boolean
  /** USDC/EURC held in its token accounts; a `null` amount is no token account. */
  tokens: { usdc_base_units: number | null, eurc_base_units: number | null } | null
}

/** A key the server holds that spends money: the faucet or the fee sponsor. */
export interface ServerWallet {
  key: 'faucet' | 'sponsor'
  configured: boolean
  account: ChainAccount | null
}

export interface ChainOverview {
  cluster: string
  program: { last_deploy_slot: number | null, upgrade_authority: string | null }
  accounts: ChainAccount[]
  wallets: ServerWallet[]
  faucet_sol_lamports: number
  faucet_token_base_units: number
  faucet_enabled: boolean
  sponsor_settle_lamports: number
  read_at: number
}

/** One starter-token claim. An empty signature is a claim still being sent. */
export interface Airdrop {
  user_id: string
  email: string
  wallet: string
  cluster: string
  sol_lamports: number
  token_base_units: number
  signature: string
  claimed_at: number
}

export interface AirdropPage {
  items: Airdrop[]
  total: number
  limit: number
  offset: number
  total_sol_lamports: number
  total_token_base_units: number
}

/** One shop in the admin's records table. */
export interface AdminShop {
  id: string
  owner: string
  name: string
  description: string
  currency: string
  products: number
  created_at: number
}

/** One product in the admin's records table. */
export interface AdminProduct {
  id: string
  shop: string
  owner: string
  name: string
  details: string
  category: string
  /** In the shop currency's base units: lamports for SOL, atoms for a stablecoin. */
  price_lamports: number
  /** The shop's currency, which the price is counted in. */
  currency: string
  created_at: number
}

/** One discount code in the admin's records table. */
export interface AdminCode {
  id: string
  code: string
  percent_off: number
  owner: string
  created_at: number
}

/** One shop report in the admin's reports table. */
export interface AdminReport {
  id: string
  shop_id: string
  /** The shop's name; empty when the shop is gone. */
  shop: string
  /** The owner's email; empty when the account is gone. */
  owner: string
  reason: string
  message: string
  /** The reporter's email when they were signed in; empty otherwise. */
  reporter: string
  /** True once an admin marked the report as handled. */
  handled: boolean
  /** True while the reported shop is hidden from buyers. */
  shop_hidden: boolean
  created_at: number
}

/** One page of any record table — they share a shape so the UI can page all. */
export interface RecordPage<T> {
  items: T[]
  total: number
  limit: number
  offset: number
}

/** The body every admin write returns. */
export interface OkResponse {
  ok: true
}

export interface SendNotificationBody {
  title: string
  body: string
  url?: string
  user_ids?: string[]
  all_users?: boolean
}

export interface SendNotificationResult extends OkResponse {
  sent: number
}

/** One UTC day of the stages the API's own rows can prove. */
export interface FunnelDay {
  day: string
  invoices: number
  shop_invoices: number
  prepared: number
  settled: number
  failed: number
  expired: number
}

export interface AdminFunnel {
  from: string
  to: string
  days: FunnelDay[]
  /** The stages only the browser reports, named so a gap is not read as a zero. */
  blind_spots: string[]
}

/**
 * Admin endpoints. Access is decided by the API (`ADMIN_EMAILS`), not by
 * the client — every call can still come back 403 and the page must handle
 * that rather than assuming anything.
 */
export function useAdminApi() {
  const config = useRuntimeConfig()
  const base = config.public.apiBase

  async function fetchStats(): Promise<AdminStats> {
    return await $fetch<AdminStats>(`${base}/api/admin/stats`, {
      headers: authHeaders()
    })
  }

  async function fetchUsers(
    search: string | undefined,
    limit: number,
    offset: number
  ): Promise<UserPage> {
    return await $fetch<UserPage>(`${base}/api/admin/users`, {
      headers: authHeaders(),
      query: { ...(search ? { search } : {}), limit, offset }
    })
  }

  /** Live invoices, read from the cluster — may fail when the RPC does. */
  async function fetchPayments(limit = 20): Promise<PaymentsPage> {
    return await $fetch<PaymentsPage>(`${base}/api/admin/payments`, {
      headers: authHeaders(),
      query: { limit }
    })
  }

  /** Program accounts, their rent, and the server wallets' balances — an RPC read. */
  async function fetchChain(): Promise<ChainOverview> {
    return await $fetch<ChainOverview>(`${base}/api/admin/chain`, {
      headers: authHeaders()
    })
  }

  /** The faucet's claims, newest first, with what it has sent in total. */
  async function fetchAirdrops(limit: number, offset: number): Promise<AirdropPage> {
    return await $fetch<AirdropPage>(`${base}/api/admin/airdrops`, {
      headers: authHeaders(),
      query: { limit, offset }
    })
  }

  /** Addresses waiting for a live cluster, newest first. */
  async function fetchWaitlist(): Promise<WaitlistPage> {
    return await $fetch<WaitlistPage>(`${base}/api/admin/waitlist`, {
      headers: authHeaders()
    })
  }

  async function removeWaitlistEntry(email: string): Promise<OkResponse> {
    // The address is a path segment, so it is encoded rather than trusted.
    return await $fetch<OkResponse>(`${base}/api/admin/waitlist/${encodeURIComponent(email)}`, {
      method: 'DELETE',
      headers: authHeaders()
    })
  }

  async function deleteUser(id: string): Promise<OkResponse> {
    return await $fetch<OkResponse>(`${base}/api/admin/users/${encodeURIComponent(id)}`, {
      method: 'DELETE',
      headers: authHeaders()
    })
  }

  /** Creates an internal-only notification for chosen accounts or everyone. */
  async function sendNotification(body: SendNotificationBody): Promise<SendNotificationResult> {
    return await $fetch<SendNotificationResult>(`${base}/api/admin/notifications`, {
      method: 'POST',
      headers: authHeaders(),
      body
    })
  }

  /** Shops, searched by name or owner. */
  async function fetchShops(search: string, limit: number, offset: number) {
    return await $fetch<RecordPage<AdminShop>>(`${base}/api/admin/shops`, {
      headers: authHeaders(),
      query: { ...(search ? { search } : {}), limit, offset }
    })
  }

  /** Products, searched by name, shop or owner. */
  async function fetchProducts(search: string, limit: number, offset: number) {
    return await $fetch<RecordPage<AdminProduct>>(`${base}/api/admin/products`, {
      headers: authHeaders(),
      query: { ...(search ? { search } : {}), limit, offset }
    })
  }

  /** Discount codes, searched by code or owner. */
  async function fetchCodes(search: string, limit: number, offset: number) {
    return await $fetch<RecordPage<AdminCode>>(`${base}/api/admin/discounts`, {
      headers: authHeaders(),
      query: { ...(search ? { search } : {}), limit, offset }
    })
  }

  /** Shop reports, searched by shop, owner, reason or reporter. */
  async function fetchReports(search: string, limit: number, offset: number) {
    return await $fetch<RecordPage<AdminReport>>(`${base}/api/admin/reports`, {
      headers: authHeaders(),
      query: { ...(search ? { search } : {}), limit, offset }
    })
  }

  async function setReportHandled(id: string, handled: boolean): Promise<OkResponse> {
    return await $fetch<OkResponse>(`${base}/api/admin/reports/${encodeURIComponent(id)}`, {
      method: 'PATCH',
      headers: authHeaders(),
      body: { handled }
    })
  }

  async function deleteReport(id: string): Promise<OkResponse> {
    return await $fetch<OkResponse>(`${base}/api/admin/reports/${encodeURIComponent(id)}`, {
      method: 'DELETE',
      headers: authHeaders()
    })
  }

  async function setShopHidden(id: string, hidden: boolean): Promise<OkResponse> {
    return await $fetch<OkResponse>(`${base}/api/admin/shops/${encodeURIComponent(id)}/hidden`, {
      method: 'PATCH',
      headers: authHeaders(),
      body: { hidden }
    })
  }

  async function updateShop(
    id: string,
    body: { name: string, description?: string }
  ): Promise<OkResponse> {
    return await $fetch<OkResponse>(`${base}/api/admin/shops/${encodeURIComponent(id)}`, {
      method: 'PATCH',
      headers: authHeaders(),
      body
    })
  }

  async function deleteShop(id: string): Promise<OkResponse> {
    return await $fetch<OkResponse>(`${base}/api/admin/shops/${encodeURIComponent(id)}`, {
      method: 'DELETE',
      headers: authHeaders()
    })
  }

  async function updateProduct(
    id: string,
    body: { name: string, details?: string, category?: string, price_lamports: number }
  ): Promise<OkResponse> {
    return await $fetch<OkResponse>(`${base}/api/admin/products/${encodeURIComponent(id)}`, {
      method: 'PATCH',
      headers: authHeaders(),
      body
    })
  }

  async function deleteProduct(id: string): Promise<OkResponse> {
    return await $fetch<OkResponse>(`${base}/api/admin/products/${encodeURIComponent(id)}`, {
      method: 'DELETE',
      headers: authHeaders()
    })
  }

  async function deleteCode(id: string): Promise<OkResponse> {
    return await $fetch<OkResponse>(`${base}/api/admin/discounts/${encodeURIComponent(id)}`, {
      method: 'DELETE',
      headers: authHeaders()
    })
  }

  /**
   * The provable funnel for the last `days` days, as inclusive UTC dates.
   * Read-only, and computed from rows the API already keeps: it survives an
   * ad-blocker that swallowed the analytics script.
   */
  async function fetchFunnel(days: number): Promise<AdminFunnel> {
    const to = new Date()
    const from = new Date(to.getTime() - (days - 1) * 86_400_000)
    const date = (value: Date) => value.toISOString().slice(0, 10)
    return await $fetch<AdminFunnel>(`${base}/api/admin/funnel`, {
      headers: authHeaders(),
      query: { from: date(from), to: date(to) }
    })
  }

  return {
    fetchStats,
    fetchFunnel,
    fetchUsers,
    fetchShops,
    fetchProducts,
    fetchCodes,
    fetchReports,
    setReportHandled,
    deleteReport,
    setShopHidden,
    updateShop,
    deleteShop,
    updateProduct,
    deleteProduct,
    deleteCode,
    fetchPayments,
    fetchChain,
    fetchAirdrops,
    fetchWaitlist,
    removeWaitlistEntry,
    deleteUser,
    sendNotification
  }
}
