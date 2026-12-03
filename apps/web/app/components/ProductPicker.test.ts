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

const hoody = product('p1', 'Hoody', true)
const shops: ShopWithProducts[] = [
  { id: 'shop', name: 'Mason', description: '', currency: 'sol', image_url: '', products: [hoody] }
]

function translate(key: string, params?: { name?: string }) {
  return params?.name ? `${key}:${params.name}` : key
}

function mountPicker(lines: CartLine[] = []) {
  return mount(ProductPicker, {
    props: { modelValue: lines, shops },
    global: { mocks: { $t: translate }, stubs: { UButton: UButtonStub } }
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
