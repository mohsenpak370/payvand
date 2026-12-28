// @vitest-environment happy-dom
import { mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, defineComponent, h, ref } from 'vue'
import type { CartLine, Product, ProductVariant, ShopWithProducts } from '~/composables/useShop'
import { lamportsToSol } from '~/composables/usePaymentApi'
import ProductPicker from './ProductPicker.vue'

/**
 * A sold-out product stays on the picker, because a counter with nothing else
 * to sell should still see its menu, but it is not orderable. The one case that
 * is not obvious: a cart loaded before the product sold out already holds a
 * line, and that line must still come off — otherwise the seller is stuck with
 * an amount they cannot charge for.
 */

/** UButton renders a `<button>`; the attributes carry `disabled` and the label. */
const UButtonStub = defineComponent({
  inheritAttrs: false,
  setup(_props, { attrs }) {
    return () => h('button', attrs)
  }
})

const UInputStub = defineComponent({
  inheritAttrs: false,
  props: { modelValue: { type: String, default: '' } },
  emits: ['update:modelValue'],
  setup(props, { attrs, emit }) {
    return () => h('input', {
      ...attrs,
      value: props.modelValue,
      onInput: (event: Event) => emit('update:modelValue', (event.target as HTMLInputElement).value)
    })
  }
})

const UIconStub = defineComponent({
  setup() {
    return () => h('span')
  }
})

function variant(id: string): ProductVariant {
  return {
    id,
    name: 'Default',
    price_lamports: 1_000_000,
    resolved_price_lamports: 1_000_000,
    is_default: true,
    created_at_unix: 0
  }
}

function product(id: string, name: string, soldOut = false): Product {
  return {
    id,
    shop_id: 'shop',
    name,
    details: '',
    category: '',
    image_url: '',
    price_lamports: 1_000_000,
    variants: [variant(`${id}-v`)],
    default_variant_id: `${id}-v`,
    sold_out: soldOut,
    created_at_unix: 0
  }
}

function multiProduct(id: string, name: string, category: string, variantNames: string[]): Product {
  return {
    ...product(id, name),
    category,
    variants: variantNames.map((variantName, index) => ({
      ...variant(`${id}-v${index}`),
      name: variantName,
      is_default: index === 0
    })),
    default_variant_id: `${id}-v0`
  }
}

const hoody = product('p1', 'Hoody', true)
const shops: ShopWithProducts[] = [
  { id: 'shop', name: 'Mason', description: '', currency: 'sol', image_url: '', products: [hoody] }
]
const longMenu: ShopWithProducts[] = [{
  id: 'menu',
  name: 'Café',
  description: '',
  currency: 'sol',
  image_url: '',
  products: [
    multiProduct('coffee', 'Coffee', 'Drinks', ['Small', 'Large']),
    multiProduct('tea', 'Tea', 'Drinks', ['Cup']),
    multiProduct('cake', 'Cake', 'Food', ['Slice', 'Whole']),
    multiProduct('bread', 'Bread', 'Food', ['Loaf'])
  ]
}]

function translate(key: string, params?: Record<string, unknown>) {
  if (params?.count !== undefined) return `${key}:${params.average}:${params.count}`
  return params?.name ? `${key}:${params.name}` : key
}

function mountPicker(lines: CartLine[] = [], pickerShops: ShopWithProducts[] = shops) {
  return mount(ProductPicker, {
    props: { modelValue: lines, shops: pickerShops },
    global: {
      mocks: { $t: translate },
      stubs: { UButton: UButtonStub, UInput: UInputStub, UIcon: UIconStub }
    }
  })
}

function button(wrapper: ReturnType<typeof mountPicker>, label: string) {
  const found = wrapper
    .findAll('button')
    .find(candidate => candidate.attributes('aria-label')?.startsWith(label))
  if (!found) throw new Error(`no ${label} button`)
  return found
}

const INCREASE = 'productPicker.increaseAria:Hoody'
const DECREASE = 'productPicker.decreaseAria:Hoody'

beforeEach(() => {
  vi.stubGlobal('ref', ref)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('lamportsToSol', lamportsToSol)
  vi.stubGlobal('useCurrencyPreference', () => ({ currency: ref('usd') }))
  vi.stubGlobal('useSolRates', () => ref(null))
  vi.stubGlobal('fiatValueOf', () => null)
  vi.stubGlobal('formatFiat', (value: number) => `${value}`)
})

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('ProductPicker and a sold-out product', () => {
  it('cannot add it to the cart', async () => {
    const wrapper = mountPicker()

    const plus = button(wrapper, INCREASE)
    expect(plus.attributes('disabled')).toBeDefined()

    await plus.trigger('click')

    expect(wrapper.emitted('update:modelValue')).toBeUndefined()
  })

  it('can still be decreased out of a cart that holds it', async () => {
    const wrapper = mountPicker([{ product: hoody, variant: hoody.variants[0]!, quantity: 1 }])

    const minus = button(wrapper, DECREASE)
    expect(minus.attributes('disabled')).toBeUndefined()

    await minus.trigger('click')

    // Zero removes the line rather than leaving a ghost at quantity nil.
    expect(wrapper.emitted('update:modelValue')?.[0]).toEqual([[]])
  })
})

describe('ProductPicker product ratings', () => {
  it('shows a rating only for products that have one', () => {
    const rated = { ...product('p2', 'Latte'), rating_average: 4.5, rating_count: 2 }
    const menu: ShopWithProducts[] = [{
      id: 'shop',
      name: 'Mason',
      description: '',
      currency: 'sol',
      image_url: '',
      products: [product('p1', 'Hoody'), rated]
    }]
    const wrapper = mountPicker([], menu)

    expect(wrapper.text()).toContain('shopRating.summary:4.5:2')
    expect(wrapper.text().match(/shopRating\.summary/g)).toHaveLength(1)
  })
})

describe('ProductPicker view for a short and a long menu', () => {
  it('keeps a menu of five options or fewer flat and without search', () => {
    const wrapper = mountPicker()

    expect(wrapper.find('input[type="search"]').exists()).toBe(false)
    expect(wrapper.findAll('button[aria-expanded]')).toHaveLength(0)
  })

  it('collapses categories by default when there are more than five options', async () => {
    const wrapper = mountPicker([], longMenu)

    expect(wrapper.find('input[type="search"]').exists()).toBe(true)
    const drinks = wrapper.findAll('button').find(candidate => candidate.text().includes('Drinks'))
    expect(drinks?.attributes('aria-expanded')).toBe('false')
    expect(wrapper.findAll('button[aria-label^="productPicker.increaseAria"]')).toHaveLength(0)

    await drinks!.trigger('click')

    const expanded = wrapper.findAll('button').find(candidate => candidate.text().includes('Drinks'))
    expect(expanded?.attributes('aria-expanded')).toBe('true')
    expect(wrapper.findAll('button[aria-label^="productPicker.increaseAria"]')).toHaveLength(3)
  })

  it('finds an option by search and opens only matching categories', async () => {
    const wrapper = mountPicker([], longMenu)
    const search = wrapper.find('input[type="search"]')

    await search.setValue('Large')

    const increases = wrapper.findAll('button[aria-label^="productPicker.increaseAria"]')
    expect(increases.map(item => item.attributes('aria-label'))).toEqual([
      'productPicker.increaseAria:Coffee · Large'
    ])
    expect(wrapper.text()).toContain('Drinks')
    expect(wrapper.text()).not.toContain('Food')

    await search.setValue('nothing-like-this')
    expect(wrapper.text()).toContain('productPicker.noResults')
  })
})
