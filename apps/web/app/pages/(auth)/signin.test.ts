// @vitest-environment happy-dom
import { mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, defineComponent, h, nextTick, onMounted, ref } from 'vue'
import Signin from './signin.vue'

/**
 * A mobile wallet answers the connect while its own app is still in front, so
 * the sign in page is hidden then. The sign-message request must wait for the
 * page to come back, or the mobile wallet adapter reports no wallet installed.
 */

const ADDRESS = '9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin'

const UButtonStub = defineComponent({
  props: {
    label: { type: String, default: '' },
    disabled: { type: Boolean, default: false },
    loading: { type: Boolean, default: false },
    block: { type: Boolean, default: false },
    size: { type: String, default: '' },
    color: { type: String, default: '' },
    variant: { type: String, default: '' },
    icon: { type: String, default: '' },
    type: { type: String, default: 'button' }
  },
  emits: ['click'],
  setup(props, { emit }) {
    return () => h('button', {
      type: props.type,
      disabled: props.disabled,
      onClick: (event: MouseEvent) => emit('click', event)
    }, props.label)
  }
})

const Stub = defineComponent({
  inheritAttrs: false,
  setup(_, { slots }) {
    return () => h('div', slots.default?.())
  }
})

function setVisibility(state: 'visible' | 'hidden') {
  Object.defineProperty(document, 'visibilityState', { value: state, configurable: true })
}

let connected: ReturnType<typeof ref<boolean>>
let publicKey: ReturnType<typeof ref<string | null>>
let selectedWallet: ReturnType<typeof ref<{ name: string } | null>>
let connect: ReturnType<typeof vi.fn>
let selectWallet: ReturnType<typeof vi.fn>
let walletChallenge: ReturnType<typeof vi.fn>
let signMessage: ReturnType<typeof vi.fn>
let signinWithWallet: ReturnType<typeof vi.fn>

beforeEach(() => {
  connected = ref(false)
  publicKey = ref<string | null>(null)
  selectedWallet = ref<{ name: string } | null>(null)
  connect = vi.fn(async () => {
    // The wallet app answers while it is still in front.
    setVisibility('hidden')
    connected.value = true
    publicKey.value = ADDRESS
  })
  selectWallet = vi.fn((wallet) => {
    selectedWallet.value = wallet
  })
  walletChallenge = vi.fn(async () => ({ message: 'sign in' }))
  signMessage = vi.fn(async () => ({ signature: new Uint8Array([1]) }))
  signinWithWallet = vi.fn(async () => {})

  vi.stubGlobal('ref', ref)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('nextTick', nextTick)
  vi.stubGlobal('onMounted', onMounted)
  vi.stubGlobal('useI18n', () => ({ t: (key: string) => key }))
  vi.stubGlobal('useSeoMeta', () => {})
  vi.stubGlobal('definePageMeta', () => {})
  vi.stubGlobal('useRoute', () => ({ query: {} }))
  vi.stubGlobal('useRouter', () => ({ replace: vi.fn(async () => {}) }))
  vi.stubGlobal('useAuth', () => ({
    signin: vi.fn(),
    ensureSession: vi.fn(async () => false),
    walletChallenge,
    signinWithWallet
  }))
  vi.stubGlobal('useSolanaWallet', () => ({
    publicKey,
    connected,
    connecting: ref(false),
    canConnect: ref(true),
    connect,
    disconnect: vi.fn()
  }))
  vi.stubGlobal('useSolanaWallets', () => ({
    wallets: ref([{ name: 'Phantom' }]),
    selectedWallet,
    selectWallet
  }))
  vi.stubGlobal('useSolanaSignMessage', () => ({
    execute: signMessage,
    loading: ref(false)
  }))
  vi.stubGlobal('safeNextPath', () => '/')
  vi.stubGlobal('apiErrorMessage', (error: unknown, fallback: string) =>
    error instanceof Error ? error.message : fallback
  )
  vi.stubGlobal('base58Encode', () => 'signature')
})

afterEach(() => {
  vi.unstubAllGlobals()
  setVisibility('visible')
})

describe('signin wallet flow', () => {
  it('waits for the page to become visible before asking for the signature', async () => {
    setVisibility('visible')
    const wrapper = mount(Signin, {
      global: {
        stubs: {
          UButton: UButtonStub,
          UFormField: Stub,
          UInput: Stub,
          PasswordField: Stub,
          UAlert: Stub,
          USeparator: Stub,
          UIcon: Stub,
          NuxtLink: Stub
        },
        mocks: {
          $t: (key: string) => key
        }
      }
    })
    await nextTick()

    const walletButton = wrapper.findAll('button')
      .find(button => button.text().includes('signin.continueWithWallet'))!
    await walletButton.trigger('click')
    await new Promise(resolve => setTimeout(resolve, 0))

    expect(connect).toHaveBeenCalled()
    expect(walletChallenge).not.toHaveBeenCalled()
    expect(signMessage).not.toHaveBeenCalled()

    setVisibility('visible')
    document.dispatchEvent(new Event('visibilitychange'))

    await vi.waitFor(() => expect(signinWithWallet).toHaveBeenCalled())
    expect(walletChallenge).toHaveBeenCalledWith(ADDRESS, 'signin')
    expect(signMessage).toHaveBeenCalled()
    wrapper.unmount()
  })
})
