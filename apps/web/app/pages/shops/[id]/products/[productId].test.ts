// @vitest-environment happy-dom
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi, type Mock } from 'vitest'
import { computed, defineComponent, h, nextTick, onMounted, reactive, ref } from 'vue'
import type { Product, ProductVariant, ShopWithProducts } from '~/composables/useShop'
import { clearShopCache, readThroughShopCache } from '~/utils/shopCache'
import { priceErrorMessage } from '~/utils/apiError'
import ProductPage from './[productId].vue'

/**
 * The product page has an Options switch. Off, the product is one item at one
 * price and no option fields show. On, each option has its own name and price
 * fields and the Add option button. Turning options off asks first, because
 * the API removes every option except the default one.
 */

function translate(key: string, params?: Record<string, unknown>) {
  return params ? `${key}:${Object.values(params).join(',')}` : key
}

const UButtonStub = defineComponent({
  name: 'UButton',
  inheritAttrs: false,
  props: {
    label: { type: String, default: '' },
    disabled: { type: Boolean, default: false },
    loading: { type: Boolean, default: false },
    icon: { type: String, default: '' },
    color: { type: String, default: '' },
    variant: { type: String, default: '' },
    size: { type: String, default: '' }
  },
  emits: ['click'],
  setup(props, { attrs, emit, slots }) {
    return () => h('button', {
      ...attrs,
      type: 'button',
      disabled: props.disabled || props.loading,
      onClick: (event: MouseEvent) => emit('click', event)
    }, props.label || slots.default?.())
  }
})

const USwitchStub = defineComponent({
  name: 'USwitch',
  props: {
    modelValue: { type: Boolean, default: false },
    disabled: { type: Boolean, default: false }
  },
  emits: ['update:modelValue'],
  setup(props, { emit }) {
    return () => h('button', {
      'type': 'button',
      'role': 'switch',
      'aria-checked': props.modelValue ? 'true' : 'false',
      'disabled': props.disabled,
      'onClick': () => emit('update:modelValue', !props.modelValue)
    })
  }
})

const UInputStub = defineComponent({
  name: 'UInput',
  inheritAttrs: false,
  props: { modelValue: { type: [String, Number], default: '' } },
  emits: ['update:modelValue'],
  setup(props, { attrs, emit }) {
    return () => h('input', {
      ...attrs,
      value: props.modelValue ?? '',
      onInput: (event: Event) => emit('update:modelValue', (event.target as HTMLInputElement).value)
    })
  }
})

const UCardStub = defineComponent({
  name: 'UCard',
  setup(_, { slots }) {
    return () => h('div', { 'data-card': '' }, [slots.header?.(), slots.default?.()])
  }
})

const UPageSectionStub = defineComponent({
  name: 'UPageSection',
  setup(_, { slots }) {
    return () => h('section', slots.default?.())
  }
})

const UFormFieldStub = defineComponent({
  name: 'UFormField',
  props: { label: { type: String, default: '' } },
  setup(props, { slots }) {
    return () => h('div', { 'data-label': props.label }, slots.default?.())
  }
})

const UModalStub = defineComponent({
  name: 'UModal',
  props: { open: { type: Boolean, default: false } },
  setup(props, { slots }) {
    return () => (props.open ? h('div', { 'data-modal': '' }, [slots.body?.()]) : null)
  }
})

const EmptyStub = defineComponent({
  inheritAttrs: false,
  setup: (_, { slots }) => () => h('div', slots.default?.())
})

function variant(
  id: string,
  name: string,
  price: number,
  isDefault = false
): ProductVariant {
  return {
    id,
    name,
    price_lamports: price,
    resolved_price_lamports: price,
    is_default: isDefault,
    created_at_unix: 0
  }
}

const SMALL = variant('v1', 'Small', 3_450_000, true)
const LARGE = variant('v2', 'Large', 4_500_000)

function product(variants: ProductVariant[], optionsEnabled: boolean): Product {
  const first = variants[0]!
  return {
    id: 'p1',
    shop_id: 'shop-1',
    name: 'Puffer',
    details: 'Puffer for fall and winter',
    category: '',
    image_url: '',
    price_lamports: first.price_lamports ?? 0,
    variants,
    default_variant_id: first.id,
    sold_out: false,
    options_enabled: optionsEnabled,
    created_at_unix: 0
  }
}

const shop = {
  id: 'shop-1',
  name: 'Mason',
  description: '',
  currency: 'usdc',
  image_url: '',
  products: []
} as unknown as ShopWithProducts

let updateProduct: Mock<(shopId: string, productId: string, input: Record<string, unknown>) => Promise<Product>>
let originalConfirm: PropertyDescriptor | undefined

/** happy-dom has no window.confirm, so the page's confirm prompt is stubbed here. */
function stubConfirm(answer: boolean) {
  const confirm = vi.fn(() => answer)
  Object.defineProperty(window, 'confirm', { value: confirm, configurable: true, writable: true })
  return confirm
}

function buttons(wrapper: ReturnType<typeof mount>) {
  return wrapper.findAll('button')
}

function addOptionButton(wrapper: ReturnType<typeof mount>) {
  return buttons(wrapper).find(button => button.text() === 'productPage.addVariant')
}

/** The options switch is the second switch on the page; sold-out is the first. */
function optionsSwitch(wrapper: ReturnType<typeof mount>) {
  const switches = wrapper.findAll('[role="switch"]')
  return switches[1]!
}

function variantNameInputs(wrapper: ReturnType<typeof mount>) {
  return wrapper.findAll('input[maxlength="20"]')
}

function priceInputs(wrapper: ReturnType<typeof mount>) {
  return wrapper.findAll('input[type="number"]')
}

async function mountPage(item: Product, read: Promise<Product> = Promise.resolve(item)) {
  const api = {
    product: vi.fn(() => read),
    get: vi.fn(async () => shop),
    categories: vi.fn(async () => ['Bakery', 'Drinks']),
    updateProduct,
    updateVariant: vi.fn(async () => item),
    setDefaultVariant: vi.fn(async () => item),
    deleteVariant: vi.fn(async () => item),
    createVariant: vi.fn(async () => item)
  }
  vi.stubGlobal('useShopApi', () => api)
  const wrapper = mount(ProductPage, {
    global: {
      stubs: {
        UPageSection: UPageSectionStub,
        NuxtLink: EmptyStub,
        UIcon: EmptyStub,
        UAlert: EmptyStub,
        UCard: UCardStub,
        UFormField: UFormFieldStub,
        UInput: UInputStub,
        RemoteImage: EmptyStub,
        UButton: UButtonStub,
        USwitch: USwitchStub,
        UBadge: EmptyStub,
        UModal: UModalStub,
        ShopsExpiredNotice: EmptyStub
      },
      mocks: { $t: translate }
    }
  })
  await flushPromises()
  await nextTick()
  return { wrapper }
}

beforeEach(() => {
  clearShopCache()
  originalConfirm = Object.getOwnPropertyDescriptor(window, 'confirm')
  updateProduct = vi.fn()
  vi.stubGlobal('ref', ref)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('reactive', reactive)
  vi.stubGlobal('onMounted', onMounted)
  vi.stubGlobal('definePageMeta', () => {})
  vi.stubGlobal('useRoute', () => ({ params: { id: 'shop-1', productId: 'p1' } }))
  vi.stubGlobal('useI18n', () => ({ t: translate }))
  vi.stubGlobal('apiErrorMessage', (error: unknown, fallback: string) =>
    error instanceof Error ? error.message : fallback
  )
  vi.stubGlobal('priceErrorMessage', priceErrorMessage)
  vi.stubGlobal('currencySymbol', (currency: string) => currency.toUpperCase())
  vi.stubGlobal('solToLamports', (value: number) => Math.round(value * 1_000_000_000))
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  if (originalConfirm) {
    Object.defineProperty(window, 'confirm', originalConfirm)
  } else {
    Reflect.deleteProperty(window, 'confirm')
  }
})

describe('product page rating', () => {
  it('shows the product rating when buyers have rated it', async () => {
    const { wrapper } = await mountPage({
      ...product([SMALL], false),
      rating_average: 4.5,
      rating_count: 2
    })

    expect(wrapper.text()).toContain('shopRating.summary:4.5,2')
  })

  it('hides the rating when the product has no votes', async () => {
    const { wrapper } = await mountPage(product([SMALL], false))

    expect(wrapper.text()).not.toContain('shopRating.summary')
  })
})

describe('product page category suggestions', () => {
  it('suggests existing categories as the seller types and picks one', async () => {
    const { wrapper } = await mountPage(product([SMALL], false))
    const input = wrapper.get('[data-label="productPage.categoryLabel"] input')

    await input.trigger('focus')
    await input.setValue('Dri')

    const suggestion = wrapper.findAll('button').find(button => button.text() === 'Drinks')
    if (!suggestion) throw new Error('no category suggestion')
    await suggestion.trigger('click')

    expect((input.element as HTMLInputElement).value).toBe('Drinks')
    expect(wrapper.text()).not.toContain('Bakery')
  })
})

describe('product page opened from a shop already read', () => {
  const nameInput = (wrapper: ReturnType<typeof mount>) =>
    wrapper.get('[data-label="productPage.nameLabel"] input')

  async function mountStale() {
    const stale = { ...product([SMALL], false), name: 'Old name' }
    await readThroughShopCache('shop-1', 'shop', async () => ({ ...shop, products: [stale] }))
    let answer!: (value: Product) => void
    const mounted = await mountPage(product([SMALL], false), new Promise<Product>((resolve) => {
      answer = resolve
    }))
    return { ...mounted, answer }
  }

  it('shows the kept product, then the fresh one', async () => {
    const { wrapper, answer } = await mountStale()
    expect((nameInput(wrapper).element as HTMLInputElement).value).toBe('Old name')
    answer(product([SMALL], false))
    await flushPromises()
    expect((nameInput(wrapper).element as HTMLInputElement).value).toBe('Puffer')
  })

  it('keeps what the seller typed before the fresh one arrived', async () => {
    const { wrapper, answer } = await mountStale()
    await nameInput(wrapper).setValue('My edit')
    answer(product([SMALL], false))
    await flushPromises()
    expect((nameInput(wrapper).element as HTMLInputElement).value).toBe('My edit')
  })
})

describe('product page save button', () => {
  function saveButton(wrapper: ReturnType<typeof mount>) {
    return buttons(wrapper).find(button => button.text() === 'productPage.saveProduct')!
  }

  it('is off until a detail changes, and off again once it is put back', async () => {
    const { wrapper } = await mountPage(product([SMALL], false))
    const category = wrapper.get('[data-label="productPage.categoryLabel"] input')

    expect(saveButton(wrapper).attributes('disabled')).toBeDefined()
    await category.setValue('Coats')
    expect(saveButton(wrapper).attributes('disabled')).toBeUndefined()
    await category.setValue('  ')
    expect(saveButton(wrapper).attributes('disabled')).toBeDefined()
  })

  it('is off again after the change is saved', async () => {
    const { wrapper } = await mountPage(product([SMALL], false))
    updateProduct.mockResolvedValue({ ...product([SMALL], false), category: 'Coats' })

    await wrapper.get('[data-label="productPage.categoryLabel"] input').setValue('Coats')
    await saveButton(wrapper).trigger('click')
    await flushPromises()

    expect(updateProduct).toHaveBeenCalledTimes(1)
    expect(saveButton(wrapper).attributes('disabled')).toBeDefined()
  })
})

describe('product page options switch', () => {
  it('shows one price and no option fields when options are off', async () => {
    const { wrapper } = await mountPage(product([SMALL], false))

    expect(optionsSwitch(wrapper).attributes('aria-checked')).toBe('false')
    expect(priceInputs(wrapper)).toHaveLength(1)
    expect(variantNameInputs(wrapper)).toHaveLength(0)
    expect(addOptionButton(wrapper)).toBeUndefined()
    expect(wrapper.text()).toContain('productPage.optionsHelp')
  })

  it('turns options on and shows the option fields', async () => {
    const { wrapper } = await mountPage(product([SMALL], false))
    updateProduct.mockResolvedValue(product([SMALL], true))

    await optionsSwitch(wrapper).trigger('click')

    await vi.waitFor(() => expect(updateProduct).toHaveBeenCalledTimes(1))
    expect(updateProduct).toHaveBeenCalledWith('shop-1', 'p1', {
      name: 'Puffer',
      details: 'Puffer for fall and winter',
      category: '',
      image_url: '',
      options_enabled: true
    })
    await nextTick()

    expect(optionsSwitch(wrapper).attributes('aria-checked')).toBe('true')
    expect(variantNameInputs(wrapper)).toHaveLength(1)
    expect(priceInputs(wrapper)).toHaveLength(1)
    expect(addOptionButton(wrapper)).toBeDefined()
  })

  it('asks before turning options off and removes the extra options', async () => {
    const { wrapper } = await mountPage(product([SMALL, LARGE], true))
    const confirm = stubConfirm(true)
    updateProduct.mockResolvedValue(product([SMALL], false))

    expect(optionsSwitch(wrapper).attributes('aria-checked')).toBe('true')
    expect(variantNameInputs(wrapper)).toHaveLength(2)
    expect(priceInputs(wrapper)).toHaveLength(2)
    expect(addOptionButton(wrapper)).toBeDefined()

    await optionsSwitch(wrapper).trigger('click')

    await vi.waitFor(() => expect(updateProduct).toHaveBeenCalledTimes(1))
    expect(confirm).toHaveBeenCalledWith('productPage.disableOptionsConfirm')
    expect(updateProduct).toHaveBeenCalledWith('shop-1', 'p1', expect.objectContaining({
      options_enabled: false
    }))
    await nextTick()

    expect(optionsSwitch(wrapper).attributes('aria-checked')).toBe('false')
    expect(priceInputs(wrapper)).toHaveLength(1)
    expect(variantNameInputs(wrapper)).toHaveLength(0)
    expect(addOptionButton(wrapper)).toBeUndefined()
  })

  it('keeps options on when the seller cancels turning them off', async () => {
    const { wrapper } = await mountPage(product([SMALL, LARGE], true))
    const confirm = stubConfirm(false)

    await optionsSwitch(wrapper).trigger('click')
    await flushPromises()

    expect(confirm).toHaveBeenCalledWith('productPage.disableOptionsConfirm')
    expect(updateProduct).not.toHaveBeenCalled()
    expect(optionsSwitch(wrapper).attributes('aria-checked')).toBe('true')
    expect(variantNameInputs(wrapper)).toHaveLength(2)
  })
})
