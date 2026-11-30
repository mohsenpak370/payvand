/**
 * The seller's shops and their product catalogues.
 *
 * Nothing here is on chain. A shop is a menu the payment page prices an invoice
 * from, and the receipt it produces travels inside the QR code — the API still
 * keeps no invoices, so a product is only a starting price the seller can pick
 * instead of typing.
 */

import type { TransactionsResponse } from '~/composables/useAuth'
import type { SupportedCurrency } from '~/composables/usePaymentApi'
import { currencySymbol, formatTokenAmount } from '~/composables/usePaymentApi'

export interface Shop {
  id: string
  name: string
  description: string
  /**
   * What the menu is priced — and charged — in. The shop's own payment page
   * prices its invoice in it, so a shop in EURC is paid in EURC.
   */
  currency: SupportedCurrency
}

/**
 * One price, written in the unit its shop charges in. Every stored price is in
 * that currency's own base units, so this is the only place that turns one into
 * money a person reads.
 */
export function priceInCurrency(amount: number, currency: SupportedCurrency): string {
  return currency === 'sol'
    ? `${lamportsToSol(amount)} SOL`
    : `${formatTokenAmount(amount, 6)} ${currencySymbol(currency)}`
}

/**
 * One way a product is sold — a size, a colour, or the product itself when it
 * has no options. Every product has at least one, and one of them is the
 * default: the first created, until the seller picks another.
 */
export interface ProductVariant {
  id: string
  name: string
  /**
   * The price written on this variant, `null` when it has none of its own and
   * follows the default variant's price. The product page says so beside the
   * empty field.
   */
  price_lamports: number | null
  /** What it actually charges: its own price, or the default's. */
  resolved_price_lamports: number
  is_default: boolean
  created_at_unix: number
}

export interface Product {
  id: string
  /** The shop this product is sold from. */
  shop_id: string
  name: string
  /** What is in it, the size, the allergens — never sent with a payment. */
  details: string
  /** The heading the menu lists it under, empty for no category. */
  category: string
  /**
   * The default variant's price, in the shop's currency's base units — every
   * receipt line and cart total is built from it, or from a variant's own. The
   * name predates the currency choice; the unit is always the shop's, never
   * assumed to be SOL.
   */
  price_lamports: number
  /** Every option the product is sold in, in creation order. */
  variants: ProductVariant[]
  /** The variant new prices are inherited from. */
  default_variant_id: string | null
  created_at_unix: number
}

/** A shop with its catalogue — what the shop page and the payment page read. */
export interface ShopWithProducts extends Shop {
  products: Product[]
}

export interface ProductInput {
  name: string
  details: string
  category: string
  /** The default variant's price. Left out by an edit that only changes text. */
  price_lamports?: number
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

/** One heading's worth of a menu, in the order the products keep. */
export interface MenuGroup {
  /** Empty for products that have no category. */
  category: string
  products: Product[]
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

/** Thin wrapper around the API, in the same shape as `usePaymentApi`. */
export function useShopApi() {
  const config = useRuntimeConfig()
  const base = config.public.apiBase

  /** Every shop the account keeps, each with its catalogue. */
  async function list(): Promise<ShopWithProducts[]> {
    return await $fetch(`${base}/api/shops`, { headers: authHeaders() })
  }

  async function get(id: string): Promise<ShopWithProducts> {
    return await $fetch(`${base}/api/shops/${id}`, { headers: authHeaders() })
  }

  async function createShop(
    body: { name: string, description: string, currency?: SupportedCurrency }
  ): Promise<Shop> {
    return await $fetch(`${base}/api/shops`, {
      method: 'POST',
      body,
      headers: authHeaders()
    })
  }

  async function updateShop(
    id: string,
    body: { name: string, description: string, currency?: SupportedCurrency }
  ): Promise<Shop> {
    return await $fetch(`${base}/api/shops/${id}`, {
      method: 'PATCH',
      body,
      headers: authHeaders()
    })
  }

  async function createProduct(shopId: string, body: ProductInput): Promise<Product> {
    return await $fetch(`${base}/api/shops/${shopId}/products`, {
      method: 'POST',
      body,
      headers: authHeaders()
    })
  }

  async function updateProduct(
    shopId: string,
    productId: string,
    body: ProductInput
  ): Promise<Product> {
    return await $fetch(`${base}/api/shops/${shopId}/products/${productId}`, {
      method: 'PATCH',
      body,
      headers: authHeaders()
    })
  }

  async function deleteProduct(shopId: string, productId: string): Promise<{ ok: boolean }> {
    return await $fetch(`${base}/api/shops/${shopId}/products/${productId}`, {
      method: 'DELETE',
      headers: authHeaders()
    })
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
    return await $fetch(
      `${base}/api/shops/${shopId}/products/${encodeURIComponent(productId)}/variants`,
      { method: 'POST', body, headers: authHeaders() }
    )
  }

  async function updateVariant(
    shopId: string,
    productId: string,
    variantId: string,
    body: VariantInput
  ): Promise<Product> {
    return await $fetch(
      `${base}/api/shops/${shopId}/products/${encodeURIComponent(productId)}/variants/${encodeURIComponent(variantId)}`,
      { method: 'PATCH', body, headers: authHeaders() }
    )
  }

  async function deleteVariant(
    shopId: string,
    productId: string,
    variantId: string
  ): Promise<Product> {
    return await $fetch(
      `${base}/api/shops/${shopId}/products/${encodeURIComponent(productId)}/variants/${encodeURIComponent(variantId)}`,
      { method: 'DELETE', headers: authHeaders() }
    )
  }

  /** Makes one variant the default: the price the others follow. */
  async function setDefaultVariant(
    shopId: string,
    productId: string,
    variantId: string
  ): Promise<Product> {
    return await $fetch(
      `${base}/api/shops/${shopId}/products/${encodeURIComponent(productId)}/variants/${encodeURIComponent(variantId)}/default`,
      { method: 'POST', headers: authHeaders() }
    )
  }

  /** The headings this shop has used, for the editor's suggestions. */
  async function categories(shopId: string): Promise<string[]> {
    const answer: { categories: string[] } = await $fetch(`${base}/api/shops/${shopId}/categories`, {
      headers: authHeaders()
    })
    return answer.categories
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
   * Asks the API for an invoice priced from the shop's own rows. Only the
   * choices travel — what each costs is looked up server-side, so a request can
   * never name its own price.
   */
  async function shopInvoice(
    shopId: string,
    items: ShopInvoiceLine[]
  ): Promise<{ payment: { id: string }, qrPayload: string }> {
    const config = useRuntimeConfig()
    return await $fetch(`${base}/api/shops/${encodeURIComponent(shopId)}/invoice`, {
      method: 'POST',
      body: {
        items,
        cluster: config.public.cluster,
        endpoint: config.public.endpoint || undefined
      }
    })
  }

  /** Remembers a heading the seller typed, whether or not a product used it. */
  async function addCategory(shopId: string, name: string): Promise<string[]> {
    const answer: { categories: string[] } = await $fetch(`${base}/api/shops/${shopId}/categories`, {
      method: 'POST',
      body: { name },
      headers: authHeaders()
    })
    return answer.categories
  }

  /** Forgets a heading; products keep the text they were saved with. */
  async function deleteCategory(shopId: string, name: string): Promise<string[]> {
    const answer: { categories: string[] } = await $fetch(
      `${base}/api/shops/${shopId}/categories/${encodeURIComponent(name)}`,
      { method: 'DELETE', headers: authHeaders() }
    )
    return answer.categories
  }

  /**
   * The payments this shop took, newest first, in the same shape as the
   * profile's history. Only invoices that say which shop they were made on are
   * here: a one-time code from before invoices kept their shop, and never
   * saved to it, is in the profile history alone.
   */
  async function transactions(shopId: string): Promise<TransactionsResponse> {
    return await $fetch(`${base}/api/shops/${encodeURIComponent(shopId)}/transactions`, {
      headers: authHeaders()
    })
  }

  return {
    list,
    get,
    createShop,
    updateShop,
    createProduct,
    updateProduct,
    deleteProduct,
    product,
    createVariant,
    updateVariant,
    deleteVariant,
    setDefaultVariant,
    publicMenu,
    shopInvoice,
    categories,
    addCategory,
    deleteCategory,
    transactions
  }
}
