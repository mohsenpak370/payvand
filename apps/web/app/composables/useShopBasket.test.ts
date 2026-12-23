import { describe, expect, it } from 'vitest'
import { ref } from 'vue'
import type { Product } from '~/composables/useShop'
import { MAX_BASKET_LINES, useShopBasket } from './useShopBasket'
import { useShopMenuBrowse } from './useShopMenuBrowse'

function product(id: string, price: number, extra: Partial<Product> = {}): Product {
  return {
    id,
    shop_id: 'shop-1',
    name: id,
    details: '',
    category: '',
    image_url: '',
    price_lamports: price,
    variants: [{
      id: `${id}-v`,
      name: '',
      price_lamports: null,
      resolved_price_lamports: price,
      is_default: true,
      created_at_unix: 0
    }],
    default_variant_id: `${id}-v`,
    created_at_unix: 0,
    ...extra
  }
}

describe('useShopBasket', () => {
  it('totals the picked lines and clears them', () => {
    const basket = useShopBasket(ref([product('tea', 300), product('cake', 450)]))
    basket.change('tea-v', 2)
    basket.change('cake-v', 1)
    expect(basket.lines.value).toHaveLength(2)
    expect(basket.total.value).toBe(1050)

    basket.change('tea-v', -5)
    expect(basket.quantities['tea-v']).toBe(0)
    expect(basket.lines.value).toHaveLength(1)

    basket.clear()
    expect(basket.lines.value).toHaveLength(0)
    expect(basket.total.value).toBe(0)
  })

  it('never orders a sold-out product, even from a stale basket', () => {
    const products = ref([product('tea', 300)])
    const basket = useShopBasket(products)
    basket.change('tea-v', 1)
    products.value = [product('tea', 300, { sold_out: true })]
    expect(basket.lines.value).toHaveLength(0)
    basket.change('tea-v', 1)
    expect(basket.quantities['tea-v']).toBe(1)
  })

  it('sets and removes a line from the cart', () => {
    const basket = useShopBasket(ref([product('tea', 300), product('cake', 450)]))
    basket.change('tea-v', 1)
    basket.set('tea-v', 5)
    expect(basket.quantities['tea-v']).toBe(5)
    expect(basket.total.value).toBe(1500)
    // Out-of-range edits clamp to what the menu counter allows.
    basket.set('tea-v', 500)
    expect(basket.quantities['tea-v']).toBe(99)
    basket.set('tea-v', -3)
    expect(basket.quantities['tea-v']).toBe(0)
    basket.change('cake-v', 2)
    basket.remove('cake-v')
    expect(basket.lines.value).toHaveLength(0)
  })

  it('is full at the line limit the API scans', () => {
    const products = ref(Array.from({ length: MAX_BASKET_LINES + 1 }, (_, i) => product(`p${i}`, 100)))
    const basket = useShopBasket(products)
    for (let i = 0; i < MAX_BASKET_LINES; i++) basket.change(`p${i}-v`, 1)
    expect(basket.full.value).toBe(true)
  })
})

describe('useShopMenuBrowse', () => {
  it('narrows by shelf and shows everything again', () => {
    const browse = useShopMenuBrowse(ref([
      product('tea', 300, { category: 'Drinks' }),
      product('coffee', 350, { category: 'Drinks' }),
      product('cake', 450, { category: 'Sweets' })
    ]))
    expect(browse.categories.value).toEqual([
      { name: 'Drinks', count: 2 },
      { name: 'Sweets', count: 1 }
    ])

    browse.category.value = 'Sweets'
    expect(browse.visibleProducts.value.map(p => p.id)).toEqual(['cake'])

    browse.showAll()
    expect(browse.visibleProducts.value).toHaveLength(3)
  })

  it('shows pictures only once some product has one', () => {
    const products = ref([product('tea', 300)])
    const browse = useShopMenuBrowse(products)
    expect(browse.showProductImages.value).toBe(false)
    products.value = [product('tea', 300, { image_url: 'https://example.com/tea.png' })]
    expect(browse.showProductImages.value).toBe(true)
  })

  it('orders the whole menu when the buyer picks a sort, and keeps headings for menu order', () => {
    const browse = useShopMenuBrowse(ref([
      product('tea', 300, { category: 'Drinks' }),
      product('cake', 450, { category: 'Sweets' }),
      product('coffee', 350, { category: 'Drinks' })
    ]))

    expect(browse.groups.value.map(group => group.category)).toEqual(['Drinks', 'Sweets'])

    browse.sort.value = 'price-asc'
    expect(browse.groups.value).toHaveLength(1)
    expect(browse.groups.value[0]!.category).toBe('')
    expect(browse.groups.value[0]!.products.map(item => item.id)).toEqual(['tea', 'coffee', 'cake'])

    browse.sort.value = 'menu'
    expect(browse.groups.value.map(group => group.category)).toEqual(['Drinks', 'Sweets'])
  })

  it('counts shelves and the All chip from the current search', () => {
    const browse = useShopMenuBrowse(ref([
      product('tea', 300, { category: 'Drinks', name: 'Green tea' }),
      product('coffee', 350, { category: 'Drinks', name: 'Coffee' }),
      product('cake', 450, { category: 'Sweets', name: 'Tea cake' })
    ]))

    expect(browse.allCount.value).toBe(3)
    expect(browse.categories.value).toEqual([
      { name: 'Drinks', count: 2 },
      { name: 'Sweets', count: 1 }
    ])

    browse.query.value = 'tea'
    expect(browse.allCount.value).toBe(2)
    expect(browse.categories.value).toEqual([
      { name: 'Drinks', count: 1 },
      { name: 'Sweets', count: 1 }
    ])

    // A selected shelf stays visible even when the search leaves it empty.
    browse.category.value = 'Sweets'
    browse.query.value = 'coffee'
    expect(browse.allCount.value).toBe(1)
    expect(browse.categories.value).toContainEqual({ name: 'Sweets', count: 0 })
  })
})
