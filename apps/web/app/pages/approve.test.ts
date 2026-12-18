// @vitest-environment happy-dom
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, defineComponent, h, nextTick, onMounted, ref } from 'vue'
import Approve from './approve.vue'
import { budgetAmountLabel, budgetBaseUnits } from '~/utils/budgetAmount'

/**
 * Plan 0030: the wallet's own browser approves the installed app's allowance.
 * Only the account's linked wallet may sign, and a ticket closes once used.
 */

const LINKED = '9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin'
const STRANGER = '7Ytt3gYJ8sQ5H3gQvG5u4WZ5j7X3n1k5F7d8n6eT4Vqy'
const APP_KEY = 'BPFLoaderUpgradeab1e11111111111111111111111'

const UButtonStub = defineComponent({
  props: { label: { type: String, default: '' }, disabled: Boolean },
  emits: ['click'],
  setup(props, { emit }) {
    return () => h('button', { disabled: props.disabled, onClick: () => emit('click') }, props.label)
  }
})
const UAlertStub = defineComponent({
  props: { title: { type: String, default: '' }, description: { type: String, default: '' } },
  setup(props) {
    return () => h('div', { 'data-alert-title': props.title }, props.description)
  }
})
const Slot = defineComponent({
  setup(_, { slots }) {
    return () => h('div', slots.default?.())
  }
})

let publicKey: ReturnType<typeof ref<string | null>>
let read: ReturnType<typeof vi.fn>
let close: ReturnType<typeof vi.fn>
let saveLimit: ReturnType<typeof vi.fn>
let success: ReturnType<typeof ref<string>>
let pageOptions: { sessionKey?: { value: string | null } } | undefined

beforeEach(() => {
  publicKey = ref<string | null>(LINKED)
  success = ref('')
  read = vi.fn(async () => ({
    session_key: APP_KEY,
    currency: 'usdc',
    limit: 50,
    intent: 'save',
    wallet: LINKED,
    expires_at: 0
  }))
  close = vi.fn(async () => {})
  saveLimit = vi.fn(async () => {
    success.value = 'saved'
  })

  vi.stubGlobal('ref', ref)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('nextTick', nextTick)
  vi.stubGlobal('onMounted', onMounted)
  vi.stubGlobal('useI18n', () => ({ t: (key: string) => key }))
  vi.stubGlobal('useSeoMeta', () => {})
  vi.stubGlobal('useRoute', () => ({ query: { ticket: 'ticket-1' } }))
  vi.stubGlobal('useAllowanceTicket', () => ({ read, close }))
  vi.stubGlobal('useSolanaWallet', () => ({ publicKey }))
  vi.stubGlobal('budgetAmountLabel', budgetAmountLabel)
  vi.stubGlobal('budgetBaseUnits', budgetBaseUnits)
  vi.stubGlobal('apiErrorMessage', (_: unknown, fallback: string) => fallback)
  vi.stubGlobal('useBudgetPage', (options: typeof pageOptions) => {
    pageOptions = options
    return {
      connected: ref(true),
      activeCurrency: ref('sol'),
      limitAmount: ref('0.1'),
      busy: ref(false),
      failure: ref(''),
      failureTitle: ref(''),
      success,
      view: ref(null),
      budgetsRead: ref(true),
      saveLimit,
      rotateToThisDevice: vi.fn(),
      refill: vi.fn()
    }
  })
})

afterEach(() => {
  vi.unstubAllGlobals()
})

function mountPage() {
  return mount(Approve, {
    global: {
      stubs: { UPageSection: Slot, UCard: Slot, UAlert: UAlertStub, UButton: UButtonStub, WalletConnect: true },
      mocks: {
        $t: (key: string, params?: Record<string, unknown>) =>
          params ? `${key} ${JSON.stringify(params)}` : key
      }
    }
  })
}

describe('approve page', () => {
  it('signs for the app key with the linked wallet, then closes the ticket', async () => {
    const wrapper = mountPage()
    await flushPromises()

    expect(pageOptions?.sessionKey?.value).toBe(APP_KEY)
    await wrapper.findAll('button').find(node => node.text() === 'approve.approve')!.trigger('click')
    await flushPromises()

    expect(saveLimit).toHaveBeenCalledOnce()
    expect(close).toHaveBeenCalledWith('ticket-1')
    expect(wrapper.find('[data-alert-title="approve.doneTitle"]').exists()).toBe(true)
  })

  it('shows the app key the ticket names, for the person to match with their app', async () => {
    const wrapper = mountPage()
    await flushPromises()

    expect(wrapper.text()).toContain(`approve.key {"key":"${APP_KEY.slice(0, 6)}…${APP_KEY.slice(-6)}"}`)
  })

  it('offers nothing to sign to a wallet that is not the linked one', async () => {
    publicKey.value = STRANGER
    const wrapper = mountPage()
    await flushPromises()

    expect(wrapper.find('[data-alert-title="approve.wrongWalletTitle"]').exists()).toBe(true)
    expect(wrapper.findAll('button').some(node => node.text() === 'approve.approve')).toBe(false)
    expect(saveLimit).not.toHaveBeenCalled()
  })

  it('says so when the ticket expired or was used', async () => {
    read.mockRejectedValueOnce(new Error('404'))
    const wrapper = mountPage()
    await flushPromises()

    expect(wrapper.find('[data-alert-title="approve.goneTitle"]').exists()).toBe(true)
  })
})
