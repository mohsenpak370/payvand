// @vitest-environment happy-dom
import { mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, defineComponent, h, ref, watch } from 'vue'
import ProfileTransactionsCard from './ProfileTransactionsCard.vue'

/**
 * Refresh and Export CSV share one group in the card header, so they stay on
 * one row with a small gap instead of being pushed apart on wide cards or
 * stacked on narrow ones.
 */

function translate(key: string, params?: Record<string, unknown>) {
  if (!params) return key
  return `${key}:${params.count ?? params.name ?? ''}`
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
  setup(props, { attrs, slots }) {
    return () => h('button', {
      ...attrs,
      type: 'button',
      disabled: props.disabled || props.loading
    }, props.label || slots.default?.())
  }
})

const UCardStub = defineComponent({
  name: 'UCard',
  setup(_, { slots }) {
    return () => h('div', { 'data-card': '' }, [slots.header?.(), slots.default?.()])
  }
})

const UModalStub = defineComponent({
  name: 'UModal',
  props: { open: { type: Boolean, default: false } },
  setup(props, { slots }) {
    return () => (props.open ? h('div', { 'data-modal': '' }, [slots.body?.()]) : null)
  }
})

const UPopoverStub = defineComponent({
  name: 'UPopover',
  props: { open: { type: Boolean, default: false } },
  setup(_, { slots }) {
    return () => h('div', { 'data-popover': '' }, slots.default?.())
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
  props: { modelValue: { type: [String, Number], default: '' } },
  emits: ['update:modelValue'],
  setup: () => () => h('input')
})

const UBadgeStub = defineComponent({
  name: 'UBadge',
  setup(_, { slots }) {
    return () => h('span', { 'data-badge': '' }, slots.default?.())
  }
})

const UIconStub = defineComponent({
  name: 'UIcon',
  props: { name: { type: String, default: '' } },
  setup: () => () => h('span')
})

const EmptyStub = defineComponent({
  setup: () => () => h('div')
})

const TX = {
  id: 'invoice-1',
  direction: 'received' as const,
  counterparty: 'wallet',
  currency: 'sol' as const,
  amount: 1,
  decimals: 9,
  amount_lamports: 1,
  memo: '',
  name: '',
  description: '',
  status: 'settled' as const,
  created_at_unix: 1,
  settled_at_unix: 1
}

const TRANSACTIONS = {
  wallet: 'So11111111111111111111111111111111111111112',
  items: [TX],
  total: 1,
  cluster: 'devnet',
  totals: {
    received: { sol: 0, usdc: 0, eurc: 0 },
    fees: { sol: 0, usdc: 0, eurc: 0 },
    spent: { sol: 0, usdc: 0, eurc: 0 }
  }
}

function mountCard(overrides: Record<string, unknown> = {}) {
  return mount(ProfileTransactionsCard, {
    props: {
      linkedWallet: 'So11111111111111111111111111111111111111112',
      transactions: null,
      loading: false,
      failure: '',
      filterKey: 'profile',
      exportOpen: false,
      ...overrides
    },
    global: {
      stubs: {
        UButton: UButtonStub,
        UCard: UCardStub,
        UModal: UModalStub,
        UPopover: UPopoverStub,
        UFormField: UFormFieldStub,
        UInput: UInputStub,
        UBadge: UBadgeStub,
        UIcon: UIconStub,
        USelect: EmptyStub,
        USwitch: EmptyStub,
        UAlert: EmptyStub
      },
      mocks: {
        $t: translate,
        referenceCode: (id: string) => id.slice(0, 8),
        formatDate: () => 'date',
        shorten: (value: string) => value,
        statusLabel: (status: string) => status
      }
    }
  })
}

function setViewport(width: number) {
  Object.defineProperty(window, 'innerWidth', { value: width, configurable: true })
}

beforeEach(() => {
  vi.stubGlobal('ref', ref)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('watch', watch)
  vi.stubGlobal('useI18n', () => ({ t: translate }))
  vi.stubGlobal('useState', (_key: string, init?: () => unknown) => ref(init ? init() : null))
  vi.stubGlobal('useFetch', () => ({ data: ref(null) }))
  vi.stubGlobal('useInvoiceCosts', () => ({ estimateInvoiceCosts: vi.fn() }))
  vi.stubGlobal('useRefund', () => ({
    refund: vi.fn(),
    refunding: ref(false),
    failure: ref('')
  }))
  vi.stubGlobal('referenceCode', (id: string) => id.slice(0, 8))
  vi.stubGlobal('formatDate', () => 'date')
  vi.stubGlobal('shorten', (value: string) => value)
  vi.stubGlobal('networkLabel', (cluster: string) => cluster)
  vi.stubGlobal('apiErrorMessage', (_error: unknown, fallback: string) => fallback)
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

describe.each([
  { name: 'desktop', width: 1280 },
  { name: 'mobile', width: 375 }
])('ProfileTransactionsCard header on $name', ({ width }) => {
  it('keeps Refresh and Export CSV in one shrink-0 gap-2 group', () => {
    setViewport(width)
    const wrapper = mountCard()

    const title = wrapper.findAll('h2').find(node => node.text() === 'profile.txTitle')
    if (!title) throw new Error('no transactions heading')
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

    const buttons = Array.from(group.querySelectorAll('button'))
    expect(buttons.map(button => button.textContent?.trim())).toEqual([
      'profile.refresh',
      'shopTransactions.exportCsv'
    ])
  })

  it('puts the hide/show toggle in the header instead of under the list', async () => {
    setViewport(width)
    const wrapper = mountCard({ transactions: TRANSACTIONS })

    const header = wrapper.find('h2').element.parentElement?.parentElement as HTMLElement
    expect(header.querySelector('button')?.textContent?.trim()).toBe('profile.hide')

    // Only the header carries the toggle; nothing sits below Load more.
    const toggles = wrapper.findAll('button')
      .filter(button => ['profile.hide', 'profile.showPayments:1'].includes(button.text()?.trim() ?? ''))
    expect(toggles).toHaveLength(1)

    await toggles[0]!.trigger('click')
    expect(header.querySelector('button')?.textContent?.trim()).toBe('profile.showPayments:1')
    expect(wrapper.find('ul').exists()).toBe(false)
    expect(wrapper.findAll('button').map(button => button.text()?.trim())).not.toContain('profile.loadMore')
  })
})
