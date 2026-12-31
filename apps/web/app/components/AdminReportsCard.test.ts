// @vitest-environment happy-dom
import { readFileSync } from 'node:fs'
import { fileURLToPath, URL as NodeURL } from 'node:url'
import { mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, defineComponent, h, ref, watch } from 'vue'
import type { AdminReport } from '~/composables/useAdminApi'
import AdminReportsCard from './AdminReportsCard.vue'

/**
 * The reports tab acts on a report without deleting it: mark it handled and
 * hide or show its shop. These tests pin the labels on both states, the events
 * the buttons send, and every new report string in all five locales.
 */

const UButtonStub = defineComponent({
  name: 'UButton',
  inheritAttrs: false,
  props: { disabled: Boolean, label: { type: String, default: '' } },
  setup(props, { attrs }) {
    return () => h('button', { ...attrs, disabled: props.disabled }, props.label)
  }
})

const UBadgeStub = defineComponent({
  name: 'UBadge',
  setup(_props, { slots }) {
    return () => h('span', { class: 'badge' }, slots.default?.())
  }
})

const UCardStub = defineComponent({
  name: 'UCard',
  setup(_props, { slots }) {
    return () => h('div', [slots.header?.(), slots.default?.()])
  }
})

const UAlertStub = defineComponent({
  name: 'UAlert',
  setup: () => () => h('div')
})

const UInputStub = defineComponent({
  name: 'UInput',
  inheritAttrs: false,
  setup(_props, { attrs }) {
    return () => h('input', attrs)
  }
})

const AdminCardHeaderStub = defineComponent({
  name: 'AdminCardHeader',
  setup: () => () => h('div')
})

function translate(key: string, params?: { count?: number, shop?: string }) {
  if (params?.count !== undefined) return `${key}:${params.count}`
  if (params?.shop !== undefined) return `${key}:${params.shop}`
  return key
}

beforeEach(() => {
  vi.stubGlobal('ref', ref)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('watch', watch)
  vi.stubGlobal('useI18n', () => ({ t: translate }))
})

afterEach(() => {
  vi.unstubAllGlobals()
})

function report(overrides: Partial<AdminReport> = {}): AdminReport {
  return {
    id: 'report-1',
    shop_id: 'shop-1',
    shop: 'Corner Shop',
    owner: 'owner@example.com',
    reason: 'fraud',
    message: 'Never sent the order.',
    reporter: '',
    handled: false,
    shop_hidden: false,
    created_at: 1,
    ...overrides
  }
}

function mountCard(item: AdminReport) {
  return mount(AdminReportsCard, {
    props: {
      reports: { items: [item], total: 1, limit: 25, offset: 0 },
      search: '',
      loading: false,
      failure: '',
      busy: false
    },
    global: {
      mocks: { $t: translate },
      stubs: {
        UCard: UCardStub,
        UButton: UButtonStub,
        UBadge: UBadgeStub,
        UAlert: UAlertStub,
        UInput: UInputStub,
        AdminCardHeader: AdminCardHeaderStub
      }
    }
  })
}

function button(wrapper: ReturnType<typeof mountCard>, labelKey: string) {
  return wrapper.findAll('button').find(node => node.attributes('aria-label') === labelKey)
}

describe('AdminReportsCard actions', () => {
  it('offers mark handled and hide shop on an open report', async () => {
    const item = report()
    const wrapper = mountCard(item)

    expect(wrapper.findAll('.badge')).toHaveLength(0)
    const handle = button(wrapper, 'admin.reports.markHandled')
    const hide = button(wrapper, 'admin.reports.hideShop')
    expect(handle).toBeDefined()
    expect(hide).toBeDefined()
    expect(button(wrapper, 'admin.reports.markOpen')).toBeUndefined()
    expect(button(wrapper, 'admin.reports.showShop')).toBeUndefined()

    await handle!.trigger('click')
    await hide!.trigger('click')
    expect(wrapper.emitted('handle')).toEqual([[item]])
    expect(wrapper.emitted('hide')).toEqual([[item]])
  })

  it('shows handled and hidden badges and the reverse actions', async () => {
    const item = report({ handled: true, shop_hidden: true })
    const wrapper = mountCard(item)

    expect(wrapper.find('.badge').text()).toBe('admin.reports.hidden')
    expect(wrapper.findAll('.badge')[1]!.text()).toBe('admin.reports.handled')
    expect(button(wrapper, 'admin.reports.markOpen')).toBeDefined()
    expect(button(wrapper, 'admin.reports.showShop')).toBeDefined()
    expect(button(wrapper, 'admin.reports.markHandled')).toBeUndefined()

    await button(wrapper, 'admin.reports.markOpen')!.trigger('click')
    await button(wrapper, 'admin.reports.showShop')!.trigger('click')
    expect(wrapper.emitted('handle')).toEqual([[item]])
    expect(wrapper.emitted('hide')).toEqual([[item]])
  })

  it('disables hiding when the reported shop is gone', () => {
    const wrapper = mountCard(report({ shop: '' }))

    expect(button(wrapper, 'admin.reports.hideShop')!.attributes('disabled')).toBeDefined()
  })
})

describe('shop report translations', () => {
  const LOCALES = ['en', 'de', 'es', 'fa', 'fr', 'ja', 'ko'] as const
  const LOCALES_DIR = new NodeURL('../../i18n/locales/', import.meta.url)

  const REPORT_KEYS = [
    'shopReport.open',
    'shopReport.title',
    'shopReport.help',
    'shopReport.reasonLabel',
    'shopReport.messageLabel',
    'shopReport.messagePlaceholder',
    'shopReport.submit',
    'shopReport.close',
    'shopReport.thanks',
    'shopReport.failure',
    'shopReport.reasons.fraud',
    'shopReport.reasons.not_delivered',
    'shopReport.reasons.abuse',
    'shopReport.reasons.other',
    'admin.reports.title',
    'admin.reports.count',
    'admin.reports.deleteFailure',
    'admin.reports.deleteAria',
    'admin.reports.handled',
    'admin.reports.hidden',
    'admin.reports.markHandled',
    'admin.reports.markOpen',
    'admin.reports.handleFailure',
    'admin.reports.hideShop',
    'admin.reports.showShop',
    'admin.reports.hideConfirm',
    'admin.reports.hideFailure'
  ]

  function lookup(tree: Record<string, unknown>, key: string): unknown {
    return key.split('.').reduce<unknown>(
      (node, part) => (node && typeof node === 'object'
        ? (node as Record<string, unknown>)[part]
        : undefined),
      tree
    )
  }

  it('defines every report string, non-empty, in all five locales', () => {
    for (const code of LOCALES) {
      const tree = JSON.parse(
        readFileSync(fileURLToPath(new NodeURL(`${code}.json`, LOCALES_DIR)), 'utf8')
      ) as Record<string, unknown>
      for (const key of REPORT_KEYS) {
        const value = lookup(tree, key)
        expect(typeof value, `${code}: ${key}`).toBe('string')
        expect((value as string).trim(), `${code}: ${key}`).not.toBe('')
      }
    }
  })

  it('keeps the confirmation placeholders in every locale', () => {
    for (const code of LOCALES) {
      const tree = JSON.parse(
        readFileSync(fileURLToPath(new NodeURL(`${code}.json`, LOCALES_DIR)), 'utf8')
      ) as Record<string, unknown>
      const text = lookup(tree, 'admin.reports.hideConfirm') as string
      expect(text, `${code}: hideConfirm`).toContain('{shop}')
    }
  })
})
