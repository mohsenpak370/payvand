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

  /** Everything the search alone leaves, before a shelf narrows it. */
  const matchingQuery = computed(() => filterProducts(products.value, query.value))

  /**
   * The shelves this shop uses, with how many products each holds. Counts
   * follow the search, so a buyer sees how many matches each shelf has before
   * tapping it; the selected shelf stays visible while it has none.
   */
  const categories = computed(() => {
    const counts = new Map<string, number>()
    for (const product of matchingQuery.value) {
      if (product.category) counts.set(product.category, (counts.get(product.category) ?? 0) + 1)
    }
    if (category.value && !counts.has(category.value)) counts.set(category.value, 0)
    return [...counts].map(([name, count]) => ({ name, count }))
  })

  /** How many products match the search, for the "All" shelf. */
  const allCount = computed(() => matchingQuery.value.length)

  /** The menu the search and the shelf leave — what the buyer reads. */
  const visibleProducts = computed(() =>
    filterProducts(products.value, query.value, category.value)
  )

  /**
   * The seller's own order keeps its headings, shelf by shelf. A chosen sort
   * (price or name) is a single ordered list across everything the search and
   * shelf leave, because a buyer asking for the lowest price wants the lowest
   * price on the menu, not only inside each heading.
   */
  const groups = computed(() => {
    if (sort.value !== 'menu') {
      return [{ category: '', products: sortProducts(visibleProducts.value, sort.value) }]
    }
    return menuGroups(visibleProducts.value)
  })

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

  return {
    query,
    category,
    sort,
    categories,
    allCount,
    visibleProducts,
    groups,
    showProductImages,
    showAll
  }
}
