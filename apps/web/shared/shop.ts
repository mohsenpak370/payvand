/**
 * The shapes a shop and its catalogue are read in.
 *
 * They live in `shared/` because the server reads a shop's menu too — the OG
 * image route fetches it — and the same shapes typed in `app/` would pull the
 * client composable that defines them into the server's type check.
 */
import type { SupportedCurrency } from './currency'

/** The currencies a shop may price in or accept for payment. */
export const SHOP_CURRENCIES: readonly SupportedCurrency[] = ['sol', 'usdc', 'eurc']

/**
 * The currencies a shop accepts for payment. Unknown entries are dropped, and
 * the pricing currency is always included so the listed price can be paid as
 * listed.
 */
export function resolveAcceptedCurrencies(
  stored: readonly string[] | undefined,
  pricing: SupportedCurrency
): SupportedCurrency[] {
  const accepted: SupportedCurrency[] = []
  for (const raw of stored ?? []) {
    const currency = raw.trim().toLowerCase() as SupportedCurrency
    if (SHOP_CURRENCIES.includes(currency) && !accepted.includes(currency)) {
      accepted.push(currency)
    }
  }
  if (!accepted.includes(pricing)) accepted.unshift(pricing)
  return accepted
}

/** The surface style of a shop's customer page. */
export type ShopTheme = 'classic' | 'soft' | 'bold'
/** The typeface a shop's customer page reads in. */
export type ShopFont = 'sans' | 'serif' | 'mono' | 'poppins' | 'quicksand' | 'playfair' | 'lora' | 'oswald'
/** How a shop's menu is arranged: rows or cards. */
export type ShopLayout = 'list' | 'grid'
/** The pattern drawn on the shop's header card, named for the kind of shop. */
export type ShopPattern = 'none' | 'fashion' | 'food' | 'fastfood' | 'beauty' | 'grocery' | 'icecream' | 'coffee' | 'pinstripe' | 'dots' | 'checker' | 'rings' | 'awning'
/** The colour scheme a shop's customer page renders in. */
export type ShopColorMode = 'auto' | 'light' | 'dark'

/** Everything a seller may choose about how their customer page looks. */
export interface ShopAppearance {
  theme: ShopTheme
  accent: string
  font: ShopFont
  layout: ShopLayout
  pattern: ShopPattern
  color_mode: ShopColorMode
}

export interface Shop {
  id: string
  name: string
  description: string
  /**
   * What the menu is priced — and charged — in. The shop's own payment page
   * prices its invoice in it, so a shop in EURC is paid in EURC.
   */
  currency: SupportedCurrency
  /**
   * The currencies the shop takes payment in, separate from the pricing
   * currency. Always includes the pricing currency; the buyer picks one in
   * the cart when the shop accepts more than one.
   */
  accepted_currencies?: SupportedCurrency[]
  /**
   * A link to a picture of the shop, drawn by each buyer's browser from
   * wherever the seller keeps it. Empty when there is none, and the page draws
   * the shop's monogram instead.
   */
  image_url: string
  /**
   * The customer page's chosen look. Optional so an older API response or a
   * test fixture still reads; `resolveShopAppearance` fills the defaults.
   */
  theme?: ShopTheme
  accent?: string
  font?: ShopFont
  layout?: ShopLayout
  pattern?: ShopPattern
  color_mode?: ShopColorMode
  /** Average star rating, rounded to two decimals; 0 when there are none. */
  rating_average?: number
  /** How many payments rated this shop. */
  rating_count?: number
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
   * A link to a picture of the product, drawn by the buyer's browser the same
   * way as the shop's. Empty when the seller has none.
   */
  image_url: string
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
  /** Whether the seller has marked this product sold out. */
  sold_out?: boolean
  /**
   * Whether the seller sells this product in options. Off, it is one item at one
   * price, and its single variant's name is never shown on the menu.
   */
  options_enabled?: boolean
  /** Average star rating of rated orders containing this product; 0 when none. */
  rating_average?: number
  /** How many rated orders contained this product. */
  rating_count?: number
  created_at_unix: number
}

/** A shop with its catalogue — what the shop page and the payment page read. */
export interface ShopWithProducts extends Shop {
  products: Product[]
}
