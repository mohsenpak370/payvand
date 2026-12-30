// @vitest-environment happy-dom
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, defineComponent, h, onMounted, ref, watch, type PropType } from 'vue'
import type { Product, ShopDiscount, ShopWithProducts } from '~/composables/useShop'
import { lamportsToSol } from '~/composables/usePaymentApi'
import { clearShopCache, readThroughShopCache } from '~/utils/shopCache'
import { priceErrorMessage } from '~/utils/apiError'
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
      onInput: (event: Event) => {
        const value = (event.target as HTMLInputElement).value
        // Nuxt UI's number input writes a number into the model, not text.
        emit('update:modelValue', attrs.type === 'number' && value !== '' ? Number(value) : value)
      }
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

const UColorPickerStub = defineComponent({
  name: 'UColorPicker',
  props: { modelValue: { type: String, default: '' } },
  emits: ['update:modelValue'],
  setup(_props, { emit }) {
    return () => h('button', {
      'type': 'button',
      'data-color-picker': '',
      'onClick': () => emit('update:modelValue', '#0EA5E9')
    })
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
  UColorPicker: UColorPickerStub,
  RemoteImage: RemoteImageStub
}

async function openDetailsEdit(wrapper: ReturnType<typeof mount>): Promise<void> {
  const edit = wrapper.findAll('button').find(button => button.text().includes('shopEditor.editShop'))
  if (!edit) throw new Error('no edit shop button')
  await edit.trigger('click')
}

async function openDesign(wrapper: ReturnType<typeof mount>): Promise<void> {
  const design = wrapper.findAll('button').find(button => button.text().includes('shopEditor.designTitle'))
  if (!design) throw new Error('no design button')
  await design.trigger('click')
}

async function mountEditor(products: Product[], initialDiscounts: ShopDiscount[] = []) {
  let discounts = initialDiscounts.map(discount => ({ ...discount }))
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
    updateProduct: vi.fn(async (_id: string, productId: string, body: Record<string, unknown>) => {
      const existing = products.find(item => item.id === productId)
      return { ...existing!, ...body, id: productId, shop_id: 'shop-1' }
    }),
    updateVariant: vi.fn(async () => ({ ok: true })),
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
    deleteProduct: vi.fn(async () => ({ ok: true })),
    shopDiscounts: vi.fn(async () => discounts.map(discount => ({ ...discount }))),
    createShopDiscount: vi.fn(async (_shopId: string, body: Record<string, unknown>) => ({
      id: 'discount-1',
      code: String(body.code).toUpperCase(),
      kind: body.kind,
      percent_off: body.percent_off ?? 0,
      amount_off: body.amount_off ?? 0,
      max_discount: body.max_discount ?? null,
      per_customer_limit: body.per_customer_limit ?? null,
      max_uses: body.max_uses ?? null,
      used: 0
    })),
    updateShopDiscount: vi.fn(async (_shopId: string, discountId: string, body: Record<string, unknown>) => {
      const existing = discounts.find(item => item.id === discountId)
      const updated: ShopDiscount = {
        id: discountId,
        code: existing?.code ?? 'SAVE10',
        kind: existing?.kind ?? 'percent',
        percent_off: existing?.percent_off ?? 10,
        amount_off: body.amount_off !== undefined ? Number(body.amount_off) : existing?.amount_off ?? 0,
        max_discount: body.max_discount !== undefined ? Number(body.max_discount) : existing?.max_discount ?? null,
        per_customer_limit: existing?.per_customer_limit ?? null,
        max_uses: existing?.max_uses ?? null,
        used: existing?.used ?? 0
      }
      discounts = discounts.map(item => (item.id === discountId ? updated : item))
      return updated
    }),
    deleteShopDiscount: vi.fn(async () => ({ ok: true }))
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
  clearShopCache()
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
  vi.stubGlobal('priceErrorMessage', priceErrorMessage)
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  localStorage.clear()
})

describe('ShopEditor categories', () => {
  it('adds a category from the manage modal even when no product has a category yet', async () => {
    const { api, wrapper } = await mountEditor([])
    api.addCategory.mockResolvedValueOnce(['Bakery', 'Drinks', 'Sweets'])

    await wrapper.get('button[aria-label="shopEditor.manageCategories"]').trigger('click')
    const modal = wrapper.get('[data-modal]')
    await modal.get('[data-label="shopEditor.categoryNewLabel"] input').setValue('Sweets')
    const add = modal.findAll('button').find(button => button.text().includes('shopEditor.categoryAdd'))
    if (!add) throw new Error('no add category button')
    await add.trigger('click')
    await flushPromises()

    expect(api.addCategory).toHaveBeenCalledWith('shop-1', 'Sweets')
    expect(modal.text()).toContain('Sweets')
  })

  it('suggests an existing category while adding a product and fills it when picked', async () => {
    const { wrapper } = await mountEditor([])

    const add = wrapper.findAll('button').find(button => button.text().includes('shopEditor.addProduct'))
    if (!add) throw new Error('no add product button')
    await add.trigger('click')
    const modal = wrapper.get('[data-modal]')
    const input = modal.get('[data-label="shopEditor.categoryLabel"] input')
    await input.trigger('focus')
    await input.setValue('Dri')

    const suggestion = modal.findAll('button').find(button => button.text() === 'Drinks')
    if (!suggestion) throw new Error('no category suggestion')
    await suggestion.trigger('click')

    expect((input.element as HTMLInputElement).value).toBe('Drinks')
  })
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

describe('ShopEditor product options', () => {
  it('lists each option with its price only when there is more than one', async () => {
    const espresso = product('p1', 'Espresso', 'Drinks')
    espresso.options_enabled = true
    espresso.variants = [
      { ...espresso.variants[0]!, name: 'Small' },
      {
        id: 'p1-v2',
        name: 'Large',
        price_lamports: 3_000_000,
        resolved_price_lamports: 3_000_000,
        is_default: false,
        created_at_unix: 0
      }
    ]
    const { wrapper } = await mountEditor([espresso, product('p2', 'Muffin', 'Bakery')])

    const lists = wrapper.findAll('[data-testid="product-options"]')
    expect(lists).toHaveLength(1)
    const rows = lists[0]!.findAll('li').map(row => row.text())
    expect(rows).toHaveLength(2)
    expect(rows[0]).toContain('Small')
    expect(rows[0]).toContain('0.002')
    expect(rows[1]).toContain('Large')
    expect(rows[1]).toContain('0.003')
  })
})

describe('ShopEditor shop details', () => {
  it('shows a summary and swaps it for the fields on edit, then closes on save', async () => {
    const { api, wrapper } = await mountEditor([product('p1', 'Espresso', 'Drinks')])

    expect(wrapper.text()).toContain('Cafe')
    expect(wrapper.find('[data-label="shopEditor.nameLabel"]').exists()).toBe(false)

    await openDetailsEdit(wrapper)
    const nameInput = wrapper.get('[data-label="shopEditor.nameLabel"] input')
    expect((nameInput.element as HTMLInputElement).value).toBe('Cafe')
    await nameInput.setValue('Cafe Two')

    const save = wrapper.findAll('button').find(button => button.text().includes('shopEditor.saveShop'))
    if (!save) throw new Error('no save shop button')
    await save.trigger('click')
    await flushPromises()

    expect(api.updateShop).toHaveBeenCalledWith('shop-1', expect.objectContaining({ name: 'Cafe Two' }))
    expect(wrapper.find('[data-label="shopEditor.nameLabel"]').exists()).toBe(false)
    expect(wrapper.text()).toContain('Cafe Two')
  })

  it('puts the saved details back when editing is cancelled', async () => {
    const { wrapper } = await mountEditor([product('p1', 'Espresso', 'Drinks')])

    await openDetailsEdit(wrapper)
    await wrapper.get('[data-label="shopEditor.nameLabel"] input').setValue('Changed')
    const cancel = wrapper.findAll('button').find(button => button.text() === 'common.cancel')
    if (!cancel) throw new Error('no cancel button')
    await cancel.trigger('click')

    expect(wrapper.find('[data-label="shopEditor.nameLabel"]').exists()).toBe(false)
    expect(wrapper.text()).toContain('Cafe')
    expect(wrapper.text()).not.toContain('Changed')
  })
})

describe('ShopEditor accepted currencies', () => {
  it('saves the chosen payment currencies with the shop', async () => {
    const { api, wrapper } = await mountEditor([product('p1', 'Espresso', 'Drinks')])

    const eurc = wrapper.findAll('button').find(button => button.text().trim() === 'EURC')
    if (!eurc) throw new Error('no EURC toggle')
    await eurc.trigger('click')
    await flushPromises()

    expect(api.updateShop).toHaveBeenCalledWith('shop-1', expect.objectContaining({
      currency: 'sol',
      accepted_currencies: ['sol', 'eurc']
    }))
  })
})

describe('ShopEditor pricing currency modal', () => {
  it('cancel closes the modal and leaves the currency as it was', async () => {
    const { api, wrapper } = await mountEditor([product('p1', 'Espresso', 'Drinks')])

    await wrapper.get('[data-label="shopEditor.pricesInLabel"] select').setValue('eurc')
    expect(wrapper.find('[data-modal]').exists()).toBe(true)

    const cancel = wrapper.findAll('button').find(button => button.text() === 'common.cancel')
    if (!cancel) throw new Error('no modal cancel button')
    await cancel.trigger('click')
    expect(wrapper.find('[data-modal]').exists()).toBe(false)
    expect(api.updateShop).not.toHaveBeenCalled()
    expect(api.updateProduct).not.toHaveBeenCalled()
  })

  it('keeps the current numbers and saves the new pricing currency', async () => {
    const { api, wrapper } = await mountEditor([product('p1', 'Espresso', 'Drinks')])

    await wrapper.get('[data-label="shopEditor.pricesInLabel"] select').setValue('usdc')
    const keep = wrapper.findAll('button').find(button => button.text().includes('shopEditor.keepPriceNumbers'))
    if (!keep) throw new Error('no keep numbers option')
    await keep.trigger('click')
    await flushPromises()

    expect(api.updateVariant).toHaveBeenCalledWith('shop-1', 'p1', 'p1-v', expect.objectContaining({
      price_lamports: 2000
    }))
    expect(api.updateProduct).toHaveBeenCalledWith('shop-1', 'p1', expect.objectContaining({
      price_lamports: 2000
    }))
    expect(api.updateShop).toHaveBeenCalledWith('shop-1', expect.objectContaining({
      currency: 'usdc',
      accepted_currencies: ['usdc', 'sol']
    }))
  })

  it('restores variant prices when the product update fails', async () => {
    const { api, wrapper } = await mountEditor([product('p1', 'Espresso', 'Drinks')])
    api.updateProduct.mockRejectedValueOnce(new Error('product update failed'))

    await wrapper.get('[data-label="shopEditor.pricesInLabel"] select').setValue('usdc')
    const keep = wrapper.findAll('button').find(button => button.text().includes('shopEditor.keepPriceNumbers'))
    if (!keep) throw new Error('no keep numbers option')
    await keep.trigger('click')
    await flushPromises()

    expect(api.updateVariant).toHaveBeenNthCalledWith(1, 'shop-1', 'p1', 'p1-v', expect.objectContaining({
      price_lamports: 2000
    }))
    expect(api.updateVariant).toHaveBeenNthCalledWith(2, 'shop-1', 'p1', 'p1-v', expect.objectContaining({
      price_lamports: 2_000_000
    }))
    expect(api.updateShop).not.toHaveBeenCalled()
    expect(wrapper.text()).toContain('shopEditor.currencyChangeFailure')
  })

  it('converts a fixed discount and a percentage cap with recalculated prices', async () => {
    const rates = { usd: 100, eur: 80, at: '' }
    vi.stubGlobal('useSolRates', () => ref(rates))
    vi.stubGlobal('fiatValueOf', (from: string, amount: number, current: typeof rates | null, target: string) => {
      if (!current) return null
      if (from === 'sol') {
        const usd = (amount / 1_000_000_000) * current.usd
        return target === 'usd' ? usd : usd * (current.eur / current.usd)
      }
      const units = amount / 1_000_000
      if (from === 'usdc') return target === 'usd' ? units : units * (current.eur / current.usd)
      return target === 'eur' ? units : units * (current.usd / current.eur)
    })
    const fixed: ShopDiscount = {
      id: 'fixed-1',
      code: 'FIVE',
      kind: 'fixed',
      percent_off: 0,
      amount_off: 2_000_000_000,
      max_discount: null,
      per_customer_limit: null,
      max_uses: null,
      used: 0
    }
    const capped: ShopDiscount = {
      id: 'capped-1',
      code: 'CAP10',
      kind: 'percent',
      percent_off: 10,
      amount_off: 0,
      max_discount: 1_000_000_000,
      per_customer_limit: null,
      max_uses: null,
      used: 0
    }
    const { api, wrapper } = await mountEditor([product('p1', 'Espresso', 'Drinks')], [fixed, capped])

    await wrapper.get('[data-label="shopEditor.pricesInLabel"] select').setValue('usdc')
    const recalculate = wrapper.findAll('button').find(button => button.text().includes('shopEditor.recalculatePrices'))
    if (!recalculate) throw new Error('no recalculate option')
    await recalculate.trigger('click')
    await flushPromises()

    expect(api.updateShopDiscount).toHaveBeenCalledWith('shop-1', 'fixed-1', {
      amount_off: 200_000_000
    })
    expect(api.updateShopDiscount).toHaveBeenCalledWith('shop-1', 'capped-1', {
      max_discount: 100_000_000
    })
    expect(api.updateShop).toHaveBeenCalledWith('shop-1', expect.objectContaining({
      currency: 'usdc'
    }))
  })

  it('restores a fixed discount and a percentage cap when the currency change fails', async () => {
    const rates = { usd: 100, eur: 80, at: '' }
    vi.stubGlobal('useSolRates', () => ref(rates))
    vi.stubGlobal('fiatValueOf', (from: string, amount: number, current: typeof rates | null, target: string) => {
      if (!current) return null
      if (from === 'sol') {
        const usd = (amount / 1_000_000_000) * current.usd
        return target === 'usd' ? usd : usd * (current.eur / current.usd)
      }
      const units = amount / 1_000_000
      if (from === 'usdc') return target === 'usd' ? units : units * (current.eur / current.usd)
      return target === 'eur' ? units : units * (current.usd / current.eur)
    })
    const fixed: ShopDiscount = {
      id: 'fixed-1',
      code: 'FIVE',
      kind: 'fixed',
      percent_off: 0,
      amount_off: 2_000_000_000,
      max_discount: null,
      per_customer_limit: null,
      max_uses: null,
      used: 0
    }
    const capped: ShopDiscount = {
      id: 'capped-1',
      code: 'CAP10',
      kind: 'percent',
      percent_off: 10,
      amount_off: 0,
      max_discount: 1_000_000_000,
      per_customer_limit: null,
      max_uses: null,
      used: 0
    }
    const { api, wrapper } = await mountEditor([], [fixed, capped])
    api.updateShop.mockRejectedValueOnce(new Error('currency change failed'))

    await wrapper.get('[data-label="shopEditor.pricesInLabel"] select').setValue('usdc')
    const recalculate = wrapper.findAll('button').find(button => button.text().includes('shopEditor.recalculatePrices'))
    if (!recalculate) throw new Error('no recalculate option')
    await recalculate.trigger('click')
    await flushPromises()

    expect(api.updateShopDiscount).toHaveBeenNthCalledWith(1, 'shop-1', 'fixed-1', {
      amount_off: 200_000_000
    })
    expect(api.updateShopDiscount).toHaveBeenNthCalledWith(2, 'shop-1', 'capped-1', {
      max_discount: 100_000_000
    })
    expect(api.updateShopDiscount).toHaveBeenNthCalledWith(3, 'shop-1', 'fixed-1', {
      amount_off: 2_000_000_000
    })
    expect(api.updateShopDiscount).toHaveBeenNthCalledWith(4, 'shop-1', 'capped-1', {
      max_discount: 1_000_000_000
    })
    expect(wrapper.text()).toContain('shopEditor.currencyChangeFailure')
  })

  it('recalculates every price in the new currency and saves it', async () => {
    const rates = { usd: 100, eur: 80, at: '' }
    vi.stubGlobal('useSolRates', () => ref(rates))
    vi.stubGlobal('fiatValueOf', (from: string, amount: number, current: typeof rates | null, target: string) => {
      if (!current) return null
      if (from === 'sol') {
        const usd = (amount / 1_000_000_000) * current.usd
        return target === 'usd' ? usd : usd * (current.eur / current.usd)
      }
      const units = amount / 1_000_000
      if (from === 'usdc') return target === 'usd' ? units : units * (current.eur / current.usd)
      return target === 'eur' ? units : units * (current.usd / current.eur)
    })
    const { api, wrapper } = await mountEditor([product('p1', 'Espresso', 'Drinks')])

    await wrapper.get('[data-label="shopEditor.pricesInLabel"] select').setValue('usdc')
    const recalculate = wrapper.findAll('button').find(button => button.text().includes('shopEditor.recalculatePrices'))
    if (!recalculate) throw new Error('no recalculate option')
    await recalculate.trigger('click')
    await flushPromises()

    expect(api.updateVariant).toHaveBeenCalledWith('shop-1', 'p1', 'p1-v', expect.objectContaining({
      price_lamports: 200000
    }))
    expect(api.updateProduct).toHaveBeenCalledWith('shop-1', 'p1', expect.objectContaining({
      price_lamports: 200000
    }))
    expect(api.updateShop).toHaveBeenCalledWith('shop-1', expect.objectContaining({
      currency: 'usdc',
      accepted_currencies: ['usdc', 'sol']
    }))
  })
})

describe('ShopEditor discount codes', () => {
  it('creates a percentage code with a cap and usage limits', async () => {
    const { api, wrapper } = await mountEditor([product('p1', 'Espresso', 'Drinks')])
    const add = wrapper.findAll('button').find(button => button.text().includes('shopEditor.addDiscount'))
    if (!add) throw new Error('no add discount button')
    await add.trigger('click')

    const modal = wrapper.get('[data-modal]')
    await modal.get('[data-label="shopEditor.discountCodeLabel"] input').setValue('save10')
    await modal.get('[data-label="shopEditor.discountPercentLabel"] input').setValue(10)
    await modal.get('[data-label="shopEditor.discountMaxLabel"] input').setValue(1)
    await modal.get('[data-label="shopEditor.discountPerCustomerLabel"] input').setValue(2)
    await modal.get('[data-label="shopEditor.discountTotalLabel"] input').setValue(5)

    // Editing number fields writes numbers into the refs; that must not throw
    // and close the modal while the seller is still typing.
    expect(wrapper.find('[data-modal]').exists()).toBe(true)

    const submit = modal.findAll('button').find(button => button.text().includes('shopEditor.addDiscount'))
    if (!submit) throw new Error('no submit discount button')
    await submit.trigger('click')
    await flushPromises()

    expect(api.createShopDiscount).toHaveBeenCalledWith('shop-1', {
      code: 'save10',
      kind: 'percent',
      percent_off: 10,
      max_discount: 1_000_000_000,
      per_customer_limit: 2,
      max_uses: 5
    })
    expect(wrapper.text()).toContain('SAVE10')
    expect(wrapper.find('[data-modal]').exists()).toBe(false)
  })
})

describe('ShopEditor design', () => {
  it('scrolls the design section into view smoothly when it opens', async () => {
    const scrollIntoView = vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(() => {})
    try {
      const { wrapper } = await mountEditor([product('p1', 'Espresso', 'Drinks')])
      await openDesign(wrapper)
      await flushPromises()

      expect(scrollIntoView).toHaveBeenCalledWith({ behavior: 'smooth', block: 'start' })
    } finally {
      scrollIntoView.mockRestore()
    }
  })

  it('opens from the details card, saves its look on its own route, then closes', async () => {
    const { api, wrapper } = await mountEditor([product('p1', 'Espresso', 'Drinks')])
    expect(wrapper.find('button[data-template="boutique"]').exists()).toBe(false)

    await openDesign(wrapper)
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
      pattern: 'none',
      color_mode: 'auto'
    })
    expect(wrapper.find('button[data-template="boutique"]').exists()).toBe(false)
    expect(wrapper.text()).toContain('shopEditor.appearanceSaved')
  })

  it('picks a custom accent colour with the same picker on every screen', async () => {
    const { api, wrapper } = await mountEditor([product('p1', 'Espresso', 'Drinks')])
    await openDesign(wrapper)

    await wrapper.get('button[aria-label="shopEditor.accentCustom"]').trigger('click')
    await wrapper.get('[data-color-picker]').trigger('click')

    const save = wrapper.findAll('button').find(button => button.text().includes('shopEditor.saveAppearance'))
    if (!save) throw new Error('no save design button')
    await save.trigger('click')
    await flushPromises()

    expect(api.updateShopAppearance).toHaveBeenCalledWith('shop-1', expect.objectContaining({
      accent: '#0ea5e9'
    }))
  })

  it('picks a header pattern for the kind of shop and saves it', async () => {
    const { api, wrapper } = await mountEditor([product('p1', 'Espresso', 'Drinks')])
    await openDesign(wrapper)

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
    expect(wrapper.find('button[data-pattern="fashion"]').exists()).toBe(false)
    expect(wrapper.text()).toContain('shopEditor.appearanceSaved')
  })

  it('puts the saved look back when the design section is cancelled', async () => {
    const { wrapper } = await mountEditor([product('p1', 'Espresso', 'Drinks')])
    await openDesign(wrapper)

    await wrapper.get('button[data-pattern="fashion"]').trigger('click')
    const cancel = wrapper.findAll('button').find(button => button.text() === 'common.cancel')
    if (!cancel) throw new Error('no cancel design button')
    await cancel.trigger('click')

    expect(wrapper.find('button[data-pattern="fashion"]').exists()).toBe(false)
    await openDesign(wrapper)
    expect(wrapper.get('button[data-pattern="fashion"]').attributes('aria-pressed')).toBe('false')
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

describe('ShopEditor coming back to a shop', () => {
  function shopWith(products: Product[]): ShopWithProducts {
    return { id: 'shop-1', name: 'Cafe', description: '', currency: 'sol', image_url: '', products } as unknown as ShopWithProducts
  }

  function mountPending() {
    let answer!: (shop: ShopWithProducts) => void
    let refuse!: (error: unknown) => void
    vi.stubGlobal('useShopApi', () => ({
      get: () => new Promise<ShopWithProducts>((resolve, reject) => {
        answer = resolve
        refuse = reject
      }),
      categories: async () => ['Drinks'],
      shopDiscounts: async () => []
    }))
    const wrapper = mount(ShopEditor, {
      props: { shopId: 'shop-1' },
      global: { stubs, mocks: { $t: translate } }
    })
    return { wrapper, answer: (shop: ShopWithProducts) => answer(shop), refuse: (error: unknown) => refuse(error) }
  }

  beforeEach(async () => {
    await readThroughShopCache('shop-1', 'shop', async () => shopWith([product('p1', 'Espresso', 'Drinks')]))
    await readThroughShopCache('shop-1', 'discounts', async () => [])
  })

  it('draws the last read on the first render, then the fresh one', async () => {
    const { wrapper, answer } = mountPending()
    expect(wrapper.text()).toContain('Espresso')
    expect(wrapper.text()).not.toContain('shopEditor.loading')

    answer(shopWith([product('p1', 'Ristretto', 'Drinks')]))
    await flushPromises()
    expect(wrapper.text()).toContain('Ristretto')
  })

  it('leaves the details form alone when the fresh read lands mid-edit', async () => {
    const { wrapper, answer } = mountPending()
    await openDetailsEdit(wrapper)
    answer(shopWith([product('p1', 'Ristretto', 'Drinks')]))
    await flushPromises()
    expect(wrapper.text()).toContain('Espresso')
  })

  it('keeps the shop on screen when the fresh read cannot reach the API', async () => {
    const { wrapper, refuse } = mountPending()
    refuse(new Error('offline'))
    await flushPromises()
    expect(wrapper.text()).toContain('Espresso')
  })
})
