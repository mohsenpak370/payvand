// What the buyer has picked from a shop's menu. Prices here are only for
// showing a running total: the invoice is priced by the API from the shop's
// own rows, given nothing but variant ids and quantities.
import { computed, reactive } from 'vue'
import type { Ref } from 'vue'
import type { Product } from '~/composables/useShop'

/** Mirrors `MAX_ITEMS` in the API: more lines than this would not scan. */
export const MAX_BASKET_LINES = 8

export function useShopBasket(products: Readonly<Ref<Product[]>>) {
  /** How many of each variant the buyer picked, keyed by variant id. */
  const quantities = reactive<Record<string, number>>({})

  /** Every variant on the menu, with the product it belongs to. */
  const options = computed(() =>
    products.value.flatMap(product =>
      product.variants.map(variant => ({ product, variant }))
    )
  )

  const lines = computed(() =>
    options.value
      .filter(option => !(option.product.sold_out ?? false))
      .map(option => ({ ...option, quantity: quantities[option.variant.id] ?? 0 }))
      .filter(line => line.quantity > 0)
  )

  const total = computed(() =>
    lines.value.reduce(
      (sum, line) => sum + line.variant.resolved_price_lamports * line.quantity,
      0
    )
  )

  /** Whether a variant not yet in the basket could still be added. */
  const full = computed(() => lines.value.length >= MAX_BASKET_LINES)

  /** Sets a line's quantity. Editing it in the cart uses the same path as the menu. */
  function set(variantId: string, quantity: number) {
    // A sold-out product cannot be ordered, even from a stale basket.
    const option = options.value.find(item => item.variant.id === variantId)
    if (option?.product.sold_out) return
    const next = Number.isFinite(quantity) ? Math.trunc(quantity) : 0
    // Zero is a value, not an absent key: a line disappears from the basket by
    // being zero, which keeps every write an assignment.
    quantities[variantId] = Math.max(0, Math.min(99, next))
  }

  function change(variantId: string, delta: number) {
    set(variantId, (quantities[variantId] ?? 0) + delta)
  }

  function remove(variantId: string) {
    set(variantId, 0)
  }

  function clear() {
    for (const key of Object.keys(quantities)) quantities[key] = 0
  }

  return { quantities, lines, total, full, set, change, remove, clear }
}
