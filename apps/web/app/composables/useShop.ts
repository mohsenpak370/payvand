/**
 * The seller's shops and their product catalogues.
 *
 * Nothing here is on chain. A shop is a menu the payment page prices an invoice
 * from, and the receipt it produces travels inside the QR code — the API still
 * keeps no invoices, so a product is only a starting price the seller can pick
 * instead of typing.
 */

import type { Product, ProductVariant, Shop, ShopAppearance, ShopWithProducts } from '#shared/shop'
import { HISTORY_CACHE, type TransactionsPage } from '~/utils/transactionsPage'
import type { SupportedCurrency } from '~/composables/usePaymentApi'
import { currencyDecimals, currencySymbol, discountedLamports, formatPriceAmount } from '~/composables/usePaymentApi'
import { dropAccountCache, readThroughAccountCache } from '~/utils/accountCache'
import {
  readShopList,
  readThroughShopCache,
  withDiscounts,
  withProduct,
  withProducts,
  withShop,
  writeThroughShopCache
} from '~/utils/shopCache'

// The shapes the catalogue is read in are shared with the server's own reads,
// so they are defined in `shared/shop.ts` and named from here.
export type {
  Product,
  ProductVariant,
  Shop,
  ShopAppearance,
  ShopColorMode,
  ShopFont,
  ShopLayout,
  ShopPattern,
  ShopTheme,
  ShopWithProducts
} from '#shared/shop'

/**
 * One price, written in the unit its shop charges in. Every stored price is in
 * that currency's own base units, so this is the only place that turns one into
 * money a person reads. It is exact: the checkout shows the same digits.
 */
export function priceInCurrency(amount: number, currency: SupportedCurrency): string {
  const figure = Number.isFinite(amount)
    ? formatPriceAmount(Math.round(amount), currencyDecimals(currency))
    : '—'
  return `${figure} ${currencySymbol(currency)}`
}

/** The three cart rows, exact, so the displayed rows subtract exactly. */
export interface CartDisplayTotals {
  subtotal: string
  saved: string
  total: string
}

/** The cart's three money rows. The total is what the invoice will charge. */
export function cartDisplayTotals(
  subtotal: number,
  total: number,
  currency: SupportedCurrency
): CartDisplayTotals {
  const difference = Math.round(subtotal) - Math.round(total)
  const saved = difference > 0 ? difference : 0
  return {
    subtotal: priceInCurrency(subtotal, currency),
    saved: `${saved > 0 ? '−' : ''}${priceInCurrency(saved, currency)}`,
    total: priceInCurrency(total, currency)
  }
}

export interface ProductInput {
  name: string
  details: string
  category: string
  /** The default variant's price. Left out by an edit that only changes text. */
  price_lamports?: number
  /** Omitted keeps the current value. */
  sold_out?: boolean
  /** Omitted keeps the current value; `false` removes the other options. */
  options_enabled?: boolean
  /** A direct https link to a picture. Omitted keeps it; empty clears it. */
  image_url?: string
}

export interface VariantInput {
  name: string
  /** `null` follows the default variant's price. */
  price_lamports: number | null
}

/** One choice a buyer made on a shop's public page. The API prices it. */
export interface ShopInvoiceLine {
  variant_id: string
  quantity: number
}

/** One accepted currency's price for the cart, before and after any code. */
export interface ShopQuoteOption {
  currency: SupportedCurrency
  /** Base units of this currency, before the discount. */
  subtotal: number
  /** Base units of this currency, after the discount. */
  total: number
}

/** One discount code defined for a shop, with its limits. */
export interface ShopDiscount {
  id: string
  code: string
  kind: 'percent' | 'fixed'
  percent_off: number
  amount_off: number
  max_discount: number | null
  per_customer_limit: number | null
  max_uses: number | null
  used: number
}

export interface ShopDiscountInput {
  code: string
  kind: 'percent' | 'fixed'
  percent_off?: number
  amount_off?: number
  max_discount?: number | null
  per_customer_limit?: number | null
  max_uses?: number | null
}

export interface AppliedDiscount {
  code: string
  percent_off: number
  amount_off?: number
  max_discount?: number
}

/**
 * What a cart costs with a code, in the shop's own currency, while the API's
 * quote is on its way. A fixed amount that would leave nothing to pay is not
 * taken off: the API refuses it, and the buyer pays the full price.
 */
export function estimateCartTotal(raw: number, discount: AppliedDiscount | null): number {
  if (!discount) return raw
  const off = discount.percent_off > 0
    ? raw - discountedLamports(raw, discount.percent_off)
    : discount.amount_off ?? 0
  const saved = Math.min(off, discount.max_discount ?? off)
  return saved < raw ? raw - saved : raw
}

/** The cart priced by the API: every accepted currency and any applied code. */
export interface ShopQuote {
  /** The shop's pricing currency. */
  currency: SupportedCurrency
  accepted_currencies: SupportedCurrency[]
  discount: AppliedDiscount | null
  options: ShopQuoteOption[]
}

/** One heading's worth of a menu, in the order the products keep. */
export interface MenuGroup {
  /** Empty for products that have no category. */
  category: string
  products: Product[]
}

/**
 * The products a buyer's search and shelf leave. The query is matched against
 * the product's name, its details, its heading and every option's name,
 * case-insensitively, so "large" finds the size and "cotton" finds the
 * description. An empty query keeps everything, and an empty shelf means
 * every shelf.
 */
export function filterProducts(products: Product[], query: string, category = ''): Product[] {
  const needle = query.trim().toLowerCase()
  return products.filter((product) => {
    if (category && product.category !== category) return false
    if (!needle) return true
    const haystack = [
      product.name,
      product.details,
      product.category,
      ...product.variants.map(variant => variant.name)
    ]
    return haystack.some(text => text.toLowerCase().includes(needle))
  })
}

/** How a buyer may order the menu they are reading. */
export type ProductSort = 'menu' | 'price-asc' | 'price-desc' | 'name'

/**
 * The products in the order the buyer asked for, as a new list — the one they
 * are reading is never rearranged in place. `menu` keeps the order the seller
 * arranged; the others sort on the price the menu shows, which is the default
 * variant's, or on the name. A stable sort keeps the seller's order between
 * products that are equal.
 */
export function sortProducts(products: Product[], sort: ProductSort): Product[] {
  const sorted = [...products]
  if (sort === 'price-asc') sorted.sort((a, b) => a.price_lamports - b.price_lamports)
  else if (sort === 'price-desc') sorted.sort((a, b) => b.price_lamports - a.price_lamports)
  else if (sort === 'name') sorted.sort((a, b) => a.name.localeCompare(b.name))
  return sorted
}

/**
 * Whether a menu shows pictures at all. One product with a link is enough for
 * every other to get a plate: a picture among plain rows would read as a
 * missing image rather than as a design, so the whole menu shows one or none.
 */
export function hasProductImages(products: Product[]): boolean {
  return products.some(product => !!product.image_url)
}

/**
 * A catalogue as a menu: products grouped under their category, headings in the
 * order they first appear. Uncategorised products keep their place rather than
 * being swept into a group at the end.
 */
export function menuGroups(products: Product[]): MenuGroup[] {
  const groups: MenuGroup[] = []
  for (const product of products) {
    const found = groups.find(group => group.category === product.category)
    if (found) found.products.push(product)
    else groups.push({ category: product.category, products: [product] })
  }
  return groups
}

/** One variant of one product, and how many of it the seller is charging for. */
export interface CartLine {
  product: Product
  variant: ProductVariant
  quantity: number
}

/** Totals the cart, in the unit the receipt is built from. */
export function cartTotal(lines: CartLine[]): number {
  return lines.reduce(
    (total, line) => total + line.variant.resolved_price_lamports * line.quantity,
    0
  )
}

/**
 * What a line is called on a receipt. A product with one option needs no
 * variant label; one sold in several is named by the option that was picked.
 */
export function variantLabel(product: Product, variant: ProductVariant): string {
  return product.variants.length > 1 ? `${product.name} · ${variant.name}` : product.name
}

/**
 * The same label, kept to the receipt's own limit (`MAX_ITEM_NAME_LEN`): every
 * line rides in the QR code, so a long product-and-variant pair is cut rather
 * than making the code unscannable.
 */
export function receiptLineName(product: Product, variant: ProductVariant): string {
  const label = variantLabel(product, variant)
  return label.length <= 32 ? label : `${label.slice(0, 31)}…`
}

/** What `POST /api/shops/{id}/ratings` answers after saving a rating. */
export interface ShopRatingResponse {
  invoice: string
  shop_id: string
  rating: number
  average: number
  count: number
}

/** What `POST /api/shops/{id}/reports` answers after saving a report. */
export interface ShopReportResponse {
  id: string
}

/** What `POST /api/shops/{id}/refunds` records and answers. */
export interface RefundResponse {
  id: string
  invoice: string
  amount: number
  currency: string
  refunded: number
  remaining: number
  signature: string
  refunded_at_unix: number
}

/** Where the shops list keeps its last answer (`accountCache.ts`). */
export const SHOP_LIST_CACHE = 'shops'

/** Thin wrapper around the API, in the same shape as `usePaymentApi`. */
export function useShopApi() {
  const config = useRuntimeConfig()
  const base = config.public.apiBase

  /** Every shop the account keeps, each with its catalogue. */
  async function list(): Promise<ShopWithProducts[]> {
    return await readThroughAccountCache(SHOP_LIST_CACHE, () =>
      readShopList(() => $fetch(`${base}/api/shops`, { headers: authHeaders() }))
    )
  }

  async function get(id: string): Promise<ShopWithProducts> {
    return await readThroughShopCache(id, 'shop', () =>
      $fetch(`${base}/api/shops/${id}`, { headers: authHeaders() })
    )
  }

  async function createShop(
    body: {
      name: string
      description: string
      currency?: SupportedCurrency
      accepted_currencies?: SupportedCurrency[]
      image_url?: string
    }
  ): Promise<Shop> {
    const created: Shop = await $fetch(`${base}/api/shops`, {
      method: 'POST',
      body,
      headers: authHeaders()
    })
    dropAccountCache(SHOP_LIST_CACHE)
    return created
  }

  async function updateShop(
    id: string,
    body: {
      name: string
      description: string
      currency?: SupportedCurrency
      accepted_currencies?: SupportedCurrency[]
      image_url?: string
    }
  ): Promise<Shop> {
    return await writeThroughShopCache(id, () =>
      $fetch(`${base}/api/shops/${id}`, {
        method: 'PATCH',
        body,
        headers: authHeaders()
      }), withShop)
  }

  /**
   * Moves the shop to another pricing currency with every price and discount
   * amount it holds, all or nothing. `from` is the currency they were converted
   * from, so a repeated request cannot convert twice.
   */
  async function changeShopCurrency(
    id: string,
    body: {
      from: SupportedCurrency
      currency: SupportedCurrency
      accepted_currencies: SupportedCurrency[]
      prices: { variant_id: string, price_lamports: number }[]
      discounts: { id: string, amount: number }[]
    }
  ): Promise<ShopWithProducts> {
    return await writeThroughShopCache(id, () =>
      $fetch(`${base}/api/shops/${id}/currency`, {
        method: 'POST',
        body,
        headers: authHeaders()
      }), (cached, shop) => ({ ...cached, shop, discounts: undefined }))
  }

  /**
   * Changes the customer page's look only. Kept apart from `updateShop` so
   * saving a template or a colour never touches the shop's name, prices or
   * currency conversion. Omitted fields keep their stored value.
   */
  async function updateShopAppearance(
    id: string,
    body: Partial<ShopAppearance>
  ): Promise<Shop> {
    return await writeThroughShopCache(id, () =>
      $fetch(`${base}/api/shops/${id}/appearance`, {
        method: 'PATCH',
        body,
        headers: authHeaders()
      }), withShop)
  }

  async function createProduct(shopId: string, body: ProductInput): Promise<Product> {
    return await writeThroughShopCache(shopId, () =>
      $fetch(`${base}/api/shops/${shopId}/products`, {
        method: 'POST',
        body,
        headers: authHeaders()
      }), (cached, created: Product) =>
      withProducts(cached, products => [...products, created]))
  }

  async function updateProduct(
    shopId: string,
    productId: string,
    body: ProductInput
  ): Promise<Product> {
    return await writeThroughShopCache(shopId, () =>
      $fetch(`${base}/api/shops/${shopId}/products/${productId}`, {
        method: 'PATCH',
        body,
        headers: authHeaders()
      }), withProduct)
  }

  async function deleteProduct(shopId: string, productId: string): Promise<{ ok: boolean }> {
    return await writeThroughShopCache(shopId, () =>
      $fetch(`${base}/api/shops/${shopId}/products/${productId}`, {
        method: 'DELETE',
        headers: authHeaders()
      }), cached =>
      withProducts(cached, products => products.filter(item => item.id !== productId)))
  }

  /** One product with its variants — what the product page opens. */
  async function product(shopId: string, productId: string): Promise<Product> {
    return await $fetch(
      `${base}/api/shops/${shopId}/products/${encodeURIComponent(productId)}`,
      { headers: authHeaders() }
    )
  }

  /** Adds a variant; every route answers the product, variants included. */
  async function createVariant(
    shopId: string,
    productId: string,
    body: VariantInput
  ): Promise<Product> {
    return await writeThroughShopCache(shopId, () =>
      $fetch(
        `${base}/api/shops/${shopId}/products/${encodeURIComponent(productId)}/variants`,
        { method: 'POST', body, headers: authHeaders() }
      ), withProduct)
  }

  async function updateVariant(
    shopId: string,
    productId: string,
    variantId: string,
    body: VariantInput
  ): Promise<Product> {
    return await writeThroughShopCache(shopId, () =>
      $fetch(
        `${base}/api/shops/${shopId}/products/${encodeURIComponent(productId)}/variants/${encodeURIComponent(variantId)}`,
        { method: 'PATCH', body, headers: authHeaders() }
      ), withProduct)
  }

  async function deleteVariant(
    shopId: string,
    productId: string,
    variantId: string
  ): Promise<Product> {
    return await writeThroughShopCache(shopId, () =>
      $fetch(
        `${base}/api/shops/${shopId}/products/${encodeURIComponent(productId)}/variants/${encodeURIComponent(variantId)}`,
        { method: 'DELETE', headers: authHeaders() }
      ), withProduct)
  }

  /** Makes one variant the default: the price the others follow. */
  async function setDefaultVariant(
    shopId: string,
    productId: string,
    variantId: string
  ): Promise<Product> {
    return await writeThroughShopCache(shopId, () =>
      $fetch(
        `${base}/api/shops/${shopId}/products/${encodeURIComponent(productId)}/variants/${encodeURIComponent(variantId)}/default`,
        { method: 'POST', headers: authHeaders() }
      ), withProduct)
  }

  /** The headings this shop has used, for the editor's suggestions. */
  async function categories(shopId: string): Promise<string[]> {
    return await readThroughShopCache(shopId, 'categories', async () => {
      const answer: { categories: string[] } = await $fetch(`${base}/api/shops/${shopId}/categories`, {
        headers: authHeaders()
      })
      return answer.categories
    })
  }

  /**
   * The shop's menu as its customers see it: name, description, currency and
   * every product with its variants. No account, because the buyer reading a
   * counter code has none.
   */
  async function publicMenu(shopId: string): Promise<ShopWithProducts> {
    return await $fetch(`${base}/api/shops/${encodeURIComponent(shopId)}/menu`)
  }

  /**
   * Prices the cart without recording anything: the total in every accepted
   * currency, before and after the discount code when one is given.
   */
  async function shopQuote(
    shopId: string,
    items: ShopInvoiceLine[],
    discountCode?: string,
    buyer?: string
  ): Promise<ShopQuote> {
    return await $fetch(`${base}/api/shops/${encodeURIComponent(shopId)}/quote`, {
      method: 'POST',
      body: {
        items,
        discount_code: discountCode?.trim() || undefined,
        buyer: buyer?.trim() || undefined
      }
    })
  }

  /**
   * Asks the API for an invoice priced from the shop's own rows. Only the
   * choices travel — what each costs is looked up server-side, so a request can
   * never name its own price. An applied discount code rides along and is
   * baked into the invoice's payload.
   */
  async function shopInvoice(
    shopId: string,
    items: ShopInvoiceLine[],
    discountCode?: string,
    buyer?: string
  ): Promise<{ payment: { id: string }, qrPayload: string }> {
    const config = useRuntimeConfig()
    return await $fetch(`${base}/api/shops/${encodeURIComponent(shopId)}/invoice`, {
      method: 'POST',
      body: {
        items,
        discount_code: discountCode?.trim() || undefined,
        buyer: buyer?.trim() || undefined,
        cluster: config.public.cluster,
        endpoint: config.public.solana?.endpoint || undefined
      }
    })
  }

  /** The signed-in owner's discount codes for one shop. */
  async function shopDiscounts(shopId: string): Promise<ShopDiscount[]> {
    return await readThroughShopCache(shopId, 'discounts', () =>
      $fetch(`${base}/api/shops/${encodeURIComponent(shopId)}/discounts`, {
        headers: authHeaders()
      })
    )
  }

  async function createShopDiscount(
    shopId: string,
    body: ShopDiscountInput
  ): Promise<ShopDiscount> {
    return await writeThroughShopCache(shopId, () =>
      $fetch(`${base}/api/shops/${encodeURIComponent(shopId)}/discounts`, {
        method: 'POST',
        body,
        headers: authHeaders()
      }), (cached, created: ShopDiscount) =>
      withDiscounts(cached, discounts => [created, ...discounts]))
  }

  async function deleteShopDiscount(
    shopId: string,
    discountId: string
  ): Promise<{ ok: boolean }> {
    return await writeThroughShopCache(shopId, () =>
      $fetch(
        `${base}/api/shops/${encodeURIComponent(shopId)}/discounts/${encodeURIComponent(discountId)}`,
        { method: 'DELETE', headers: authHeaders() }
      ), cached =>
      withDiscounts(cached, discounts => discounts.filter(item => item.id !== discountId)))
  }

  /**
   * Emails the buyer their receipt for an invoice they paid. No account: a
   * buyer scanning a counter code has none, and the address is only what the
   * message is sent to.
   */
  async function emailReceipt(
    shopId: string,
    body: { invoice: string, email: string }
  ): Promise<{ ok: boolean }> {
    return await $fetch(`${base}/api/shops/${encodeURIComponent(shopId)}/receipt`, {
      method: 'POST',
      body
    })
  }

  /**
   * The shop's settlements as a file. `fetch` rather than `$fetch` because the
   * answer is a file: its name and whether the range was cut are in headers,
   * not in a body this app would parse.
   */
  async function exportTransactions(
    shopId: string,
    range: { from?: string, to?: string }
  ): Promise<{ blob: Blob, filename: string, truncated: boolean }> {
    const query = new URLSearchParams()
    if (range.from) query.set('from', range.from)
    if (range.to) query.set('to', range.to)
    const response = await fetch(
      `${base}/api/shops/${encodeURIComponent(shopId)}/transactions.csv?${query.toString()}`,
      { headers: authHeaders() }
    )
    if (!response.ok) {
      // The API's own sentence names what was wrong with the range.
      const answer: { error?: string } | null = await response.json().catch(() => null)
      throw new Error(answer?.error || `Export failed (${response.status})`)
    }
    const disposition = response.headers.get('content-disposition') ?? ''
    const named = /filename="([^"]+)"/.exec(disposition)?.[1]
    return {
      blob: await response.blob(),
      filename: named || `shop-${shopId}-payments.csv`,
      truncated: response.headers.get('x-export-truncated') === 'true'
    }
  }

  /** Remembers a heading the seller typed, whether or not a product used it. */
  async function addCategory(shopId: string, name: string): Promise<string[]> {
    return await writeThroughShopCache(shopId, async () => {
      const answer: { categories: string[] } = await $fetch(`${base}/api/shops/${shopId}/categories`, {
        method: 'POST',
        body: { name },
        headers: authHeaders()
      })
      return answer.categories
    }, (cached, categories) => ({ ...cached, categories }))
  }

  /** Renames a heading on every product of the shop that uses it. */
  async function renameCategory(shopId: string, name: string, newName: string): Promise<string[]> {
    return await writeThroughShopCache(shopId, async () => {
      const answer: { categories: string[] } = await $fetch(
        `${base}/api/shops/${shopId}/categories/${encodeURIComponent(name)}`,
        { method: 'PATCH', body: { name: newName }, headers: authHeaders() }
      )
      return answer.categories
    }, (cached, categories) => ({
      ...withProducts(cached, products => products.map(product =>
        product.category === name ? { ...product, category: newName } : product
      )),
      categories
    }))
  }

  /** Removes a heading from every product of the shop and from its suggestions. */
  async function deleteCategory(shopId: string, name: string): Promise<string[]> {
    return await writeThroughShopCache(shopId, async () => {
      const answer: { categories: string[] } = await $fetch(
        `${base}/api/shops/${shopId}/categories/${encodeURIComponent(name)}`,
        { method: 'DELETE', headers: authHeaders() }
      )
      return answer.categories
    }, (cached, categories) => ({
      ...withProducts(cached, products => products.map(product =>
        product.category === name ? { ...product, category: '' } : product
      )),
      categories
    }))
  }

  /**
   * The payments this shop took, newest first, in the same shape as the
   * profile's history. Only invoices that say which shop they were made on are
   * here: a one-time code from before invoices kept their shop, and never
   * saved to it, is in the profile history alone.
   */
  async function transactions(
    shopId: string,
    page: { limit?: number, offset?: number } = {}
  ): Promise<TransactionsPage> {
    const query = new URLSearchParams()
    if (page.limit !== undefined) query.set('limit', String(page.limit))
    if (page.offset !== undefined) query.set('offset', String(page.offset))
    const suffix = query.toString() ? `?${query.toString()}` : ''
    return await $fetch(`${base}/api/shops/${encodeURIComponent(shopId)}/transactions${suffix}`, {
      headers: authHeaders()
    })
  }

  /**
   * Records a refund the shop's wallet sent back to the buyer (plan 0023).
   * The API checks the transfer on chain before it records anything.
   */
  async function refundTransaction(
    shopId: string,
    body: { invoice: string, amount: number, signature: string, note?: string }
  ): Promise<RefundResponse> {
    try {
      return await $fetch(`${base}/api/shops/${encodeURIComponent(shopId)}/refunds`, {
        method: 'POST',
        body,
        headers: authHeaders()
      })
    } finally {
      // A kept row would still offer the refund that was just made.
      dropAccountCache(HISTORY_CACHE)
    }
  }

  /**
   * Rates a shop for one settled payment. No account is needed: the paid
   * invoice is the proof, and sending again for the same invoice changes it.
   */
  async function rateShop(
    shopId: string,
    body: { invoice: string, rating: number }
  ): Promise<ShopRatingResponse> {
    const rated: ShopRatingResponse = await $fetch(`${base}/api/shops/${encodeURIComponent(shopId)}/ratings`, {
      method: 'POST',
      body,
      headers: authHeaders()
    })
    dropAccountCache(HISTORY_CACHE)
    return rated
  }

  /**
   * Reports a shop for bad behavior, such as fraud. No account is needed:
   * anyone who saw the shop can report it, and a signed-in reporter's account
   * rides along so the admin can name them.
   */
  async function reportShop(
    shopId: string,
    body: { reason: string, message: string }
  ): Promise<ShopReportResponse> {
    return await $fetch(`${base}/api/shops/${encodeURIComponent(shopId)}/reports`, {
      method: 'POST',
      body,
      headers: authHeaders()
    })
  }

  return {
    list,
    get,
    createShop,
    updateShop,
    changeShopCurrency,
    updateShopAppearance,
    createProduct,
    updateProduct,
    deleteProduct,
    product,
    createVariant,
    updateVariant,
    deleteVariant,
    setDefaultVariant,
    publicMenu,
    shopQuote,
    shopInvoice,
    shopDiscounts,
    createShopDiscount,
    deleteShopDiscount,
    emailReceipt,
    exportTransactions,
    categories,
    addCategory,
    renameCategory,
    deleteCategory,
    transactions,
    refundTransaction,
    rateShop,
    reportShop
  }
}
