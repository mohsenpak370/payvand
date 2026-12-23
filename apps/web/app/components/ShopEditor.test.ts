// @vitest-environment happy-dom
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, defineComponent, h, onMounted, ref, watch, type PropType } from 'vue'
import type { Product } from '~/composables/useShop'
import { lamportsToSol } from '~/composables/usePaymentApi'
import ShopEditor from './ShopEditor.vue'

/**
 * The product filters narrow the catalogue and reset a heading that no product
 * uses any more; the Products header keeps its three actions in one group on
 * both phone and desktop layouts.
 */

function translate(key: string, params?: Record<string, unknown>) {
  if (!params) return key
  return `${key}:${params.name ?? params.count ?? ''}`
}

function product(id: string, name: string, category: string): Product {
  return {
    id,
    shop_id: 'shop-1',
    name,
    details: '',
    category,
    image_url: '',
    price_lamports: 2_000_000,
    variants: [{
      id: `${id}-v`,
      name: 'Default',
      price_lamports: 2_000_000,
      resolved_price_lamports: 2_000_000,
      is_default: true,
      created_at_unix: 0
    }],
    default_variant_id: `${id}-v`,
    sold_out: false,
    created_at_unix: 0
  }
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
      'type': 'button',
      'disabled': props.disabled || props.loading,
      'data-icon': props.icon || undefined,
      'onClick': (event: MouseEvent) => {
        if (!props.disabled && !props.loading) emit('click', event)
      }
    }, props.label || slots.default?.())
  }
})

const UModalStub = defineComponent({
  name: 'UModal',
  props: { open: { type: Boolean, default: false } },
  setup(props, { slots }) {
    return () => (props.open
      ? h('div', { 'data-modal': '' }, [slots.body?.(), slots.footer?.()])
      : null)
  }
})

const UPopoverStub = defineComponent({
  name: 'UPopover',
  props: { open: { type: Boolean, default: false } },
  emits: ['update:open'],
  setup(props, { emit, slots }) {
    return () => h('div', { 'data-popover': '' }, [
      h('div', {
        onClick: () => emit('update:open', !props.open)
      }, slots.default?.()),
      props.open
        ? h('div', {
            'data-popover-content': '',
            'onClick': (event: Event) => event.stopPropagation()
          }, slots.content?.())
        : null
    ])
  }
})

const UFormFieldStub = defineComponent({
  name: 'UFormField',
  props: { label: { type: String, default: '' } },
  setup(props, { slots }) {
    return () => h('div', { 'data-label': props.label }, slots.default?.())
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
      value: props.modelValue,
      onInput: (event: Event) => emit('update:modelValue', (event.target as HTMLInputElement).value)
    })
  }
})

const USelectStub = defineComponent({
  name: 'USelect',
  inheritAttrs: false,
  props: {
    modelValue: { type: [String, Number], default: '' },
    items: {
      type: Array as PropType<{ label: string, value: string | number }[]>,
      default: () => []
    }
  },
  emits: ['update:modelValue'],
  setup(props, { attrs, emit }) {
    return () => h('select', {
      ...attrs,
      value: props.modelValue,
      onChange: (event: Event) => emit('update:modelValue', (event.target as HTMLSelectElement).value)
    }, props.items.map(item => h('option', { value: item.value }, item.label)))
  }
})

const UCardStub = defineComponent({
  name: 'UCard',
  setup(_, { slots }) {
    return () => h('div', { 'data-card': '' }, [slots.header?.(), slots.default?.()])
  }
})

const UBadgeStub = defineComponent({
  name: 'UBadge',
  setup(_, { slots }) {
    return () => h('span', { 'data-badge': '' }, slots.default?.())
  }
})

const UAlertStub = defineComponent({
  name: 'UAlert',
  props: {
    title: { type: String, default: '' },
    description: { type: String, default: '' }
  },
  setup(props, { slots }) {
    return () => h('div', { 'data-alert': props.title }, [props.description, slots.default?.()])
  }
})

const UIconStub = defineComponent({
  name: 'UIcon',
  props: { name: { type: String, default: '' } },
  setup(props) {
    return () => h('span', { 'data-icon': props.name })
  }
})

const RemoteImageStub = defineComponent({
  name: 'RemoteImage',
  setup: () => () => h('span', { 'data-image': '' })
})

const stubs = {
  UButton: UButtonStub,
  UModal: UModalStub,
  UPopover: UPopoverStub,
  UFormField: UFormFieldStub,
  UInput: UInputStub,
  USelect: USelectStub,
  UCard: UCardStub,
  UBadge: UBadgeStub,
  UAlert: UAlertStub,
  UIcon: UIconStub,
  RemoteImage: RemoteImageStub
}

async function mountEditor(products: Product[]) {
  const api = {
    get: vi.fn(async () => ({
      id: 'shop-1',
      name: 'Cafe',
      description: '',
      currency: 'sol',
      image_url: '',
      products
    })),
    categories: vi.fn(async () => ['Bakery', 'Drinks']),
    addCategory: vi.fn(async () => ['Bakery', 'Drinks']),
    renameCategory: vi.fn(async () => ['Bakery', 'Drinks']),
    deleteCategory: vi.fn(async () => ['Bakery', 'Drinks']),
    createProduct: vi.fn(),
    updateProduct: vi.fn(),
    updateVariant: vi.fn(),
    updateShop: vi.fn(async (_id: string, body: Record<string, unknown>) => ({
      id: 'shop-1',
      name: body.name,
      description: body.description,
      currency: body.currency,
      accepted_currencies: body.accepted_currencies,
      image_url: body.image_url,
      products
    })),
    updateShopAppearance: vi.fn(async (_id: string, body: Record<string, string>) => ({
      id: 'shop-1',
      name: 'Cafe',
      description: '',
      currency: 'sol',
      image_url: '',
      products,
      ...body
    })),
    deleteProduct: vi.fn(async () => ({ ok: true }))
  }
  vi.stubGlobal('useShopApi', () => api)

  const wrapper = mount(ShopEditor, {
    props: { shopId: 'shop-1' },
    global: { stubs, mocks: { $t: translate } }
  })
  await flushPromises()
  return { api, wrapper }
}

function setViewport(width: number) {
  Object.defineProperty(window, 'innerWidth', { value: width, configurable: true })
}

beforeEach(() => {
  localStorage.clear()
  vi.stubGlobal('ref', ref)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('watch', watch)
  vi.stubGlobal('onMounted', onMounted)
  vi.stubGlobal('useI18n', () => ({ t: translate }))
  vi.stubGlobal('useCurrencyPreference', () => ({ currency: ref('usd') }))
  vi.stubGlobal('useSolRates', () => ref(null))
  vi.stubGlobal('lamportsToSol', lamportsToSol)
  vi.stubGlobal('solToLamports', (value: number) => Math.round(value * 1_000_000_000))
  vi.stubGlobal('currencySymbol', (currency: string) => currency.toUpperCase())
  vi.stubGlobal('fiatValueOf', () => null)
  vi.stubGlobal('formatFiat', (value: number) => String(value))
  vi.stubGlobal('apiErrorMessage', (_error: unknown, fallback: string) => fallback)
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  localStorage.clear()
})

describe('ShopEditor product filters', () => {
  it('resets category, availability, and view from the filter popover', async () => {
    const { wrapper } = await mountEditor([product('p1', 'Espresso', 'Drinks')])

    await wrapper.get('button[aria-label="shopEditor.filters"]').trigger('click')

    const select = (label: string) =>
      wrapper.get(`[data-label="${label}"] select`).element as HTMLSelectElement
    const reset = () => {
      const found = wrapper.findAll('button').find(button => button.text() === 'shopEditor.resetFilters')
      if (!found) throw new Error('no reset filters button')
      return found
    }

    expect(reset().attributes('disabled')).toBeDefined()

    await wrapper.get('[data-label="shopEditor.filterCategory"] select').setValue('Drinks')
    await wrapper.get('[data-label="shopEditor.filterStock"] select').setValue('sold_out')
    await wrapper.get('[data-label="shopEditor.viewLabel"] select').setValue('tree')

    expect(select('shopEditor.filterCategory').value).toBe('Drinks')
    expect(select('shopEditor.filterStock').value).toBe('sold_out')
    expect(select('shopEditor.viewLabel').value).toBe('tree')
    expect(reset().attributes('disabled')).toBeUndefined()

    await reset().trigger('click')

    expect(select('shopEditor.filterCategory').value).toBe('all')
    expect(select('shopEditor.filterStock').value).toBe('all')
    expect(select('shopEditor.viewLabel').value).toBe('list')
    expect(reset().attributes('disabled')).toBeDefined()
  })

  it('resets the category filter when the last product under it is removed', async () => {
    const { api, wrapper } = await mountEditor([
      product('p1', 'Espresso', 'Drinks'),
      product('p2', 'Muffin', 'Bakery')
    ])
    vi.stubGlobal('confirm', vi.fn(() => true))

    await wrapper.get('button[aria-label="shopEditor.filters"]').trigger('click')
    await wrapper.get('[data-label="shopEditor.filterCategory"] select').setValue('Drinks')

    expect(wrapper.text()).not.toContain('Muffin')

    await wrapper.get('button[aria-label="shopEditor.removeAria:Espresso"]').trigger('click')
    await flushPromises()

    expect(api.deleteProduct).toHaveBeenCalledWith('shop-1', 'p1')
    expect((wrapper.get('[data-label="shopEditor.filterCategory"] select').element as HTMLSelectElement).value).toBe('all')
    expect(wrapper.text()).toContain('Muffin')
  })
})

describe('ShopEditor accepted currencies', () => {
  it('saves the chosen payment currencies with the shop', async () => {
    const { api, wrapper } = await mountEditor([product('p1', 'Espresso', 'Drinks')])

    const eurc = wrapper.findAll('button').find(button => button.text().trim() === 'EURC')
    if (!eurc) throw new Error('no EURC toggle')
    await eurc.trigger('click')

    const save = wrapper.findAll('button').find(button => button.text().includes('shopEditor.saveShop'))
    if (!save) throw new Error('no save shop button')
    await save.trigger('click')
    await flushPromises()

    expect(api.updateShop).toHaveBeenCalledWith('shop-1', expect.objectContaining({
      currency: 'sol',
      accepted_currencies: ['sol', 'eurc']
    }))
  })

  it('keeps the new pricing currency accepted when the shop changes currency', async () => {
    const { api, wrapper } = await mountEditor([])

    await wrapper.get('[data-label="shopEditor.pricesInLabel"] select').setValue('eurc')
    const save = wrapper.findAll('button').find(button => button.text().includes('shopEditor.saveShop'))
    if (!save) throw new Error('no save shop button')
    await save.trigger('click')
    await flushPromises()

    expect(api.updateShop).toHaveBeenCalledWith('shop-1', expect.objectContaining({
      currency: 'eurc',
      accepted_currencies: ['eurc', 'sol']
    }))
  })
})

describe('ShopEditor design', () => {
  it('picks a template and saves its look on its own route', async () => {
    const { api, wrapper } = await mountEditor([product('p1', 'Espresso', 'Drinks')])

    await wrapper.get('button[data-template="boutique"]').trigger('click')

    const save = wrapper.findAll('button').find(button => button.text().includes('shopEditor.saveAppearance'))
    if (!save) throw new Error('no save design button')
    await save.trigger('click')
    await flushPromises()

    expect(api.updateShopAppearance).toHaveBeenCalledWith('shop-1', {
      theme: 'soft',
      accent: '#be185d',
      font: 'serif',
      layout: 'grid',
      pattern: 'none'
    })
    expect(wrapper.text()).toContain('shopEditor.appearanceSaved')
  })

  it('picks a header pattern for the kind of shop and saves it', async () => {
    const { api, wrapper } = await mountEditor([product('p1', 'Espresso', 'Drinks')])

    const fashion = wrapper.get('button[data-pattern="fashion"]')
    await fashion.trigger('click')
    expect(fashion.attributes('aria-pressed')).toBe('true')

    const save = wrapper.findAll('button').find(button => button.text().includes('shopEditor.saveAppearance'))
    if (!save) throw new Error('no save design button')
    await save.trigger('click')
    await flushPromises()

    expect(api.updateShopAppearance).toHaveBeenCalledWith('shop-1', expect.objectContaining({
      pattern: 'fashion'
    }))
    expect(wrapper.text()).toContain('shopEditor.appearanceSaved')
  })
})

describe.each([
  { name: 'desktop', width: 1280 },
  { name: 'mobile', width: 375 }
])('ShopEditor Products card header on $name', ({ width }) => {
  it('keeps manage, filters, and add in one nowrap gap-2 group', async () => {
    setViewport(width)
    const { wrapper } = await mountEditor([product('p1', 'Espresso', 'Drinks')])

    const title = wrapper.findAll('h2').find(node => node.text() === 'shopEditor.productsTitle')
    if (!title) throw new Error('no Products heading')
    const header = title.element.parentElement?.parentElement as HTMLElement
    const group = header.children[1] as HTMLElement

    expect(header.classList).toContain('flex')
    expect(header.classList).toContain('flex-col')
    expect(header.classList).toContain('gap-2')
    expect(header.classList).toContain('sm:flex-row')
    expect(header.classList).toContain('sm:items-center')
    expect(header.classList).toContain('sm:justify-between')
    expect(header.classList).toContain('sm:gap-3')

    expect(group.classList).toContain('flex')
    expect(group.classList).toContain('shrink-0')
    expect(group.classList).toContain('items-center')
    expect(group.classList).toContain('gap-2')
    expect(group.classList).toContain('self-start')

    const buttons = Array.from(group.querySelectorAll('button'))
    expect(buttons.map(button => button.getAttribute('aria-label') ?? button.textContent?.trim())).toEqual([
      'shopEditor.manageCategories',
      'shopEditor.filters',
      'shopEditor.addProduct'
    ])
  })
})
