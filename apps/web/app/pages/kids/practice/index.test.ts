// @vitest-environment happy-dom
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, defineComponent, h, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import PracticePage from './index.vue'

const wallet = vi.hoisted(() => ({ open: vi.fn() }))
vi.mock('~/utils/kidsWallet', () => ({ openKidsWallet: wallet.open }))

const readBalance = vi.fn()
const completeLab = vi.fn()
const profile = ref({ nickname: 'Sam', currency: 'usdc' })

const UButton = defineComponent({
  props: { label: { type: String, default: '' } },
  setup: props => () => h('button', { type: 'button' }, props.label)
})
const slot = { template: '<div><slot /></div>' }
const global = {
  stubs: {
    UButton,
    UAlert: true,
    USkeleton: true,
    UCard: slot,
    KidsAskCard: true,
    KidsPayCard: true,
    KidsMoneyCard: true
  },
  mocks: { $t: (key: string) => key, formatPriceAmount: (value: number) => String(value) }
}

const originalVisibility = Object.getOwnPropertyDescriptor(document, 'visibilityState')

function setVisibility(state: 'visible' | 'hidden') {
  Object.defineProperty(document, 'visibilityState', { configurable: true, value: state })
}

beforeEach(() => {
  wallet.open.mockReset().mockResolvedValue({ address: 'ME' })
  readBalance.mockReset().mockResolvedValue(0)
  completeLab.mockReset()
  profile.value = { nickname: 'Sam', currency: 'usdc' }
  vi.stubGlobal('ref', ref)
  vi.stubGlobal('shallowRef', shallowRef)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('watch', watch)
  vi.stubGlobal('onMounted', onMounted)
  vi.stubGlobal('onBeforeUnmount', onBeforeUnmount)
  vi.stubGlobal('useRoute', () => ({ query: {}, fullPath: '/kids/practice' }))
  vi.stubGlobal('useRouter', () => ({ replace: vi.fn() }))
  vi.stubGlobal('useKidsMode', () => ({ profile, completeLab }))
  vi.stubGlobal('useKidsPayment', () => ({ balance: readBalance }))
  setVisibility('visible')
})
afterEach(() => {
  if (originalVisibility) Object.defineProperty(document, 'visibilityState', originalVisibility)
  vi.unstubAllGlobals()
})

describe('the kids practice page', () => {
  it('checks the balance again when the page becomes visible, so the first-wallet badge can appear', async () => {
    const page = mount(PracticePage, { global })
    await flushPromises()
    expect(readBalance).toHaveBeenCalledTimes(1)
    expect(completeLab).not.toHaveBeenCalled()

    readBalance.mockResolvedValue(1_000_000)
    setVisibility('hidden')
    document.dispatchEvent(new Event('visibilitychange'))
    await flushPromises()
    expect(readBalance).toHaveBeenCalledTimes(1)

    setVisibility('visible')
    document.dispatchEvent(new Event('visibilitychange'))
    await flushPromises()
    expect(readBalance).toHaveBeenCalledTimes(2)
    expect(completeLab).toHaveBeenCalledWith('wallet-ready')

    page.unmount()
    document.dispatchEvent(new Event('visibilitychange'))
    await flushPromises()
    expect(readBalance).toHaveBeenCalledTimes(2)
  })
})
