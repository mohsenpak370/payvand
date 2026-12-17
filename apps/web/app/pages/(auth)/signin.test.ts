// @vitest-environment happy-dom
import { mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi, type Mock } from 'vitest'
import { computed, defineComponent, h, nextTick, onMounted, ref, watch } from 'vue'
import Signin from './signin.vue'
import { useWalletSignIn } from '~/composables/useWalletSignIn'
import { MOBILE_WALLET_ADAPTER_NAME, walletSignsInOnConnect } from '~/utils/mobileWalletAdapter'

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
let solanaWallet: ReturnType<typeof ref<{ signIn?: unknown } | null>>
let signinWithWallet: ReturnType<typeof vi.fn>
let wallets: ReturnType<typeof ref<{ name: string, capabilities?: { signIn?: boolean } }[]>>
let walletSignInInput: ReturnType<typeof vi.fn>
let signIn: Mock<(input: unknown) => Promise<unknown>>
let replace: ReturnType<typeof vi.fn>
let disconnectNow: ReturnType<typeof vi.fn>
let disconnectFailure: ReturnType<typeof ref<string>>
let disconnectBlocked: ReturnType<typeof ref<boolean>>

const SIGN_IN_INPUT = {
  domain: 'localhost:3000',
  statement: 'Sign in to Payvand.',
  uri: 'http://localhost:3000',
  version: '1',
  nonce: 'nonce-1'
}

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
  solanaWallet = ref<{ signIn?: unknown } | null>({ signIn: (input: unknown) => signIn(input) })
  signinWithWallet = vi.fn(async () => {})
  wallets = ref<{ name: string, capabilities?: { signIn?: boolean } }[]>([{ name: 'Phantom' }])
  walletSignInInput = vi.fn(async () => ({
    purpose: 'signin',
    expires_at: Math.floor(Date.now() / 1000) + 300,
    input: SIGN_IN_INPUT
  }))
  signIn = vi.fn(async () => ({
    account: { address: ADDRESS },
    signedMessage: new Uint8Array([2]),
    signature: new Uint8Array([1])
  }))
  replace = vi.fn(async () => {})
  disconnectNow = vi.fn(async () => {})
  disconnectFailure = ref('')
  disconnectBlocked = ref(false)

  vi.stubGlobal('ref', ref)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('nextTick', nextTick)
  vi.stubGlobal('onMounted', onMounted)
  vi.stubGlobal('watch', watch)
  vi.stubGlobal('useI18n', () => ({ t: (key: string) => key }))
  vi.stubGlobal('useSeoMeta', () => {})
  vi.stubGlobal('definePageMeta', () => {})
  vi.stubGlobal('useRoute', () => ({ query: {} }))
  vi.stubGlobal('useRouter', () => ({ replace }))
  vi.stubGlobal('useAuth', () => ({
    signin: vi.fn(),
    ensureSession: vi.fn(async () => false)
  }))
  vi.stubGlobal('useWalletAuth', () => ({
    walletSignInInput,
    signinWithWallet
  }))
  vi.stubGlobal('useWalletSignIn', useWalletSignIn)
  vi.stubGlobal('walletSignsInOnConnect', walletSignsInOnConnect)
  vi.stubGlobal('useSolanaWallet', () => ({
    publicKey,
    connected,
    connecting: ref(false),
    canConnect: ref(true),
    connect,
    disconnect: vi.fn(),
    wallet: solanaWallet
  }))
  vi.stubGlobal('useSolanaWallets', () => ({
    wallets,
    selectedWallet,
    selectWallet
  }))
  vi.stubGlobal('useWalletDisconnect', () => ({
    disconnecting: ref(false),
    failure: disconnectFailure,
    blocked: disconnectBlocked,
    disconnectNow
  }))
  vi.stubGlobal('safeNextPath', () => '/')
  vi.stubGlobal('apiErrorMessage', (error: unknown, fallback: string) =>
    error instanceof Error ? error.message : fallback
  )
  vi.stubGlobal('encodeBase58', () => 'signature')
})

afterEach(() => {
  vi.unstubAllGlobals()
  setVisibility('visible')
})

describe('signin wallet flow', () => {
  it('waits for the page to become visible before asking for the sign-in', async () => {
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
    expect(signIn).not.toHaveBeenCalled()

    setVisibility('visible')
    document.dispatchEvent(new Event('visibilitychange'))

    await vi.waitFor(() => expect(signinWithWallet).toHaveBeenCalledWith(ADDRESS, 'signature', 'nonce-1'))
    expect(signIn).toHaveBeenCalledWith(SIGN_IN_INPUT)
    wrapper.unmount()
  })

  it('signs an Android wallet in with one wallet visit', async () => {
    setVisibility('visible')
    wallets.value = [{ name: MOBILE_WALLET_ADAPTER_NAME, capabilities: { signIn: true } }]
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
        mocks: { $t: (key: string) => key }
      }
    })
    // The fields are fetched on load, before the tap.
    await vi.waitFor(() => expect(walletSignInInput).toHaveBeenCalledWith('signin'))

    const walletButton = wrapper.findAll('button')
      .find(button => button.text().includes('signin.continueWithWallet'))!
    await walletButton.trigger('click')

    await vi.waitFor(() => expect(signinWithWallet).toHaveBeenCalled())
    expect(signIn).toHaveBeenCalledWith(SIGN_IN_INPUT)
    expect(signinWithWallet).toHaveBeenCalledWith(ADDRESS, 'signature', 'nonce-1')
    // No second visit: no plain connect, one sign-in.
    expect(connect).not.toHaveBeenCalled()
    expect(signIn).toHaveBeenCalledTimes(1)
    expect(replace).toHaveBeenCalledWith('/')
    wrapper.unmount()
  })

  it('says so when the wallet cannot sign in, instead of failing in the wallet', async () => {
    setVisibility('visible')
    solanaWallet.value = {}
    const wrapper = mount(Signin, {
      global: {
        stubs: {
          UButton: UButtonStub,
          UFormField: Stub,
          UInput: Stub,
          PasswordField: Stub,
          UAlert: { props: ['description'], setup: (props: { description?: string }) => () => h('p', props.description) },
          USeparator: Stub,
          UIcon: Stub,
          NuxtLink: Stub
        },
        mocks: { $t: (key: string) => key }
      }
    })
    await nextTick()
    const walletButton = wrapper.findAll('button')
      .find(button => button.text().includes('signin.continueWithWallet'))!
    await walletButton.trigger('click')

    await vi.waitFor(() => expect(wrapper.text()).toContain('signin.cannotSignIn'))
    expect(signIn).not.toHaveBeenCalled()
    expect(signinWithWallet).not.toHaveBeenCalled()
    wrapper.unmount()
  })
})

describe('signin wallet disconnect', () => {
  const AlertStub = defineComponent({
    props: { title: { type: String, default: '' } },
    setup(props, { slots }) {
      return () => h('div', [props.title, slots.description?.()])
    }
  })

  function mountPage() {
    return mount(Signin, {
      global: {
        stubs: {
          UButton: UButtonStub,
          UFormField: Stub,
          UInput: Stub,
          PasswordField: Stub,
          UAlert: AlertStub,
          USeparator: Stub,
          UIcon: Stub,
          NuxtLink: Stub
        },
        mocks: { $t: (key: string) => key }
      }
    })
  }

  it('goes through the shared guarded disconnect action', async () => {
    connected.value = true
    publicKey.value = ADDRESS
    const wrapper = mountPage()
    await nextTick()

    const button = wrapper.findAll('button')
      .find(b => b.text() === 'signin.disconnect')!
    await button.trigger('click')

    expect(disconnectNow).toHaveBeenCalledOnce()
    wrapper.unmount()
  })

  it('shows the open-allowance warning when disconnect is blocked', async () => {
    connected.value = true
    publicKey.value = ADDRESS
    disconnectBlocked.value = true
    disconnectFailure.value = 'profile.unlinkBlocked'
    const wrapper = mountPage()
    await nextTick()

    expect(wrapper.text()).toContain('profile.unlinkBlockedTitle')
    expect(wrapper.text()).toContain('profile.unlinkBlocked')
    expect(wrapper.text()).toContain('profile.unlinkBlockedAction')
    wrapper.unmount()
  })
})
