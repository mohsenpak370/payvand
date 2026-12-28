// @vitest-environment happy-dom
import { mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, defineComponent, h } from 'vue'
import type { Product, ProductVariant } from '~/composables/useShop'
import ShopMenuProduct from './ShopMenuProduct.vue'

/**
 * A product with no options (or one default option) is one item: the menu
 * names it once in the heading and shows its price. Only two or more options
 * put option names on the menu.
 */

const RemoteImageStub = defineComponent({
  setup: () => () => h('div')
})

const UButtonStub = defineComponent({
  name: 'UButton',
  inheritAttrs: false,
  setup(_props, { attrs }) {
    return () => h('button', attrs)
  }
})

function variant(id: string, name: string, isDefault = false): ProductVariant {
  return {
    id,
    name,
    price_lamports: 3_450_000,
    resolved_price_lamports: 3_450_000,
    is_default: isDefault,
    created_at_unix: 0
  }
}

function product(name: string, variants: ProductVariant[]): Product {
  return {
    id: 'p1',
    shop_id: 'shop',
    name,
    details: `${name} for fall and winter`,
    category: '',
    image_url: '',
    price_lamports: 3_450_000,
    variants,
    default_variant_id: variants[0]?.id ?? null,
    options_enabled: variants.length > 1,
    created_at_unix: 0
  }
}

function mountProduct(item: Product) {
  return mount(ShopMenuProduct, {
    props: {
      product: item,
      currency: 'usdc',
      showImage: false,
      quantities: {},
      basketFull: false
    },
    global: {
      mocks: {
        $t: (key: string, params?: Record<string, unknown>) =>
          params?.count !== undefined ? `${key}:${params.average}:${params.count}` : key
      },
      stubs: { RemoteImage: RemoteImageStub, UButton: UButtonStub }
    }
  })
}

beforeEach(() => {
  vi.stubGlobal('computed', computed)
})

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('ShopMenuProduct and options', () => {
  it('shows the product name once when it has one option', () => {
    const wrapper = mountProduct(product('Puffer', [variant('v1', 'Default', true)]))

    const named = wrapper.findAll('p').filter(node => node.text() === 'Puffer')
    expect(named).toHaveLength(1)
    expect(wrapper.text()).toContain('Puffer for fall and winter')
    expect(wrapper.text()).toContain('3.45 USDC')
    expect(wrapper.text()).not.toContain('Default')
  })

  it('names each option when there are two or more', () => {
    const wrapper = mountProduct(product('Puffer', [
      variant('v1', 'Small', true),
      variant('v2', 'Large')
    ]))

    expect(wrapper.text()).toContain('Puffer')
    expect(wrapper.text()).toContain('Small')
    expect(wrapper.text()).toContain('Large')
  })

  it('shows a product rating with its vote count only when rated', () => {
    const unrated = mountProduct(product('Puffer', [variant('v1', 'Default', true)]))
    expect(unrated.text()).not.toContain('shopRating.summary')

    const rated = mountProduct({
      ...product('Puffer', [variant('v1', 'Default', true)]),
      rating_average: 4.5,
      rating_count: 2
    })
    expect(rated.text()).toContain('shopRating.summary:4.5:2')
  })
})
