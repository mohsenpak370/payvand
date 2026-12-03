// How a buyer narrows and orders a shop's menu: a search, a shelf and a sort.
// None of it touches the basket — a product filtered out of view keeps
// whatever quantity the buyer already picked.
import { computed, ref } from 'vue'
import type { Ref } from 'vue'
import type { Product, ProductSort } from '~/composables/useShop'
import { filterProducts, hasProductImages, menuGroups, sortProducts } from '~/composables/useShop'

export function useShopMenuBrowse(products: Readonly<Ref<Product[]>>) {
  /** What the buyer is looking for, and which shelf they are on. */
  const query = ref('')
  const category = ref('')

  /** How the buyer has ordered the menu; `menu` is the seller's own order. */
  const sort = ref<ProductSort>('menu')

  /** The shelves this shop uses, with how many products each holds. */
  const categories = computed(() => {
    const counts = new Map<string, number>()
    for (const product of products.value) {
      if (product.category) counts.set(product.category, (counts.get(product.category) ?? 0) + 1)
    }
    return [...counts].map(([name, count]) => ({ name, count }))
  })

  /** The menu the search and the shelf leave — what the buyer reads. */
  const visibleProducts = computed(() =>
    filterProducts(products.value, query.value, category.value)
  )

  /**
   * The same menu in the buyer's order, shelf by shelf: a sort rearranges the
   * products inside each heading, never the headings themselves, so the menu
   * keeps its shape however it is ordered.
   */
  const groups = computed(() =>
    menuGroups(visibleProducts.value).map(group => ({
      ...group,
      products: sortProducts(group.products, sort.value)
    }))
  )

  /**
   * Pictures appear for every product only once one of them has one; otherwise
   * the menu is text, and a plate among plain rows would read as a missing image
   * rather than as a design. Read from the whole menu, so the rows keep their
   * shape as the buyer narrows it.
   */
  const showProductImages = computed(() => hasProductImages(products.value))

  function showAll() {
    query.value = ''
    category.value = ''
  }

  return { query, category, sort, categories, visibleProducts, groups, showProductImages, showAll }
}
