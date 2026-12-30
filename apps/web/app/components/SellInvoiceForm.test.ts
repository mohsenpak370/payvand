// @vitest-environment happy-dom
import { shallowMount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { SellPageState } from '~/composables/useSellPage'
import SellInvoiceForm from './SellInvoiceForm.vue'

const TOO_SMALL = 'The minimum is 0.063485 USDC.'

beforeEach(() => {
  vi.stubGlobal('useI18n', () => ({ t: (key: string) => key }))
})

afterEach(() => {
  vi.unstubAllGlobals()
})

function formWith(state: { sellingFromShops: boolean, priceTooSmall: string }) {
  return shallowMount(SellInvoiceForm, {
    props: {
      sell: { discounts: [], shops: [], cart: [], netQuote: {}, failure: '', ...state } as unknown as SellPageState
    },
    global: {
      mocks: { networkLabel: (cluster: string) => cluster },
      stubs: {
        ...Object.fromEntries([
          'WalletConnect', 'UAlert', 'URadioGroup', 'ProductPicker', 'UInput', 'USelect',
          'UButton', 'USwitch', 'UTextarea', 'CalculatorModal'
        ].map(name => [name, true])),
        UCard: { template: '<div><slot name="header" /><slot /></div>' },
        UFormField: { props: ['help'], template: '<div>{{ help }}<slot /></div>' },
        InvoiceSplitNote: { template: '<div data-note />' }
      }
    }
  })
}

describe('a price below the minimum on the sell form', () => {
  it('says why a cart cannot be charged, where there is no price field to say it', () => {
    const form = formWith({ sellingFromShops: true, priceTooSmall: TOO_SMALL })

    expect(form.text()).toContain(TOO_SMALL)
    expect(form.find('[data-note]').exists()).toBe(false)
  })

  it('shows the fee note when the price can settle', () => {
    const form = formWith({ sellingFromShops: true, priceTooSmall: '' })

    expect(form.find('[data-note]').exists()).toBe(true)
  })
})
