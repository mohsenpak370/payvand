// @vitest-environment happy-dom
import { mount } from '@vue/test-utils'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { computed, defineComponent, h, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import WalletConnect from './WalletConnect.vue'

const WALLET = 'Phantom'

const UButtonStub = defineComponent({
  props: { label: { type: String, default: '' } },
  emits: ['click'],
  setup(props, { emit }) {
    return () => h('button', {
      onClick: (event: MouseEvent) => emit('click', event)
    }, props.label)
  }
})

const UAlertStub = defineComponent({
  props: {
    title: { type: String, default: '' },
    description: { type: String, default: '' }
  },
  setup(props, { slots }) {
    return () => h('div', { 'data-alert-title': props.title }, [
      props.description,
      slots.default?.(),
      slots.description?.()
    ])
  }
})

const UBadgeStub = defineComponent({
  setup(_, { slots }) {
    return () => h('span', slots.default?.())
  }
})

const NuxtLinkStub = defineComponent({
  props: { to: { type: String, default: '' } },
  setup(props, { slots }) {
    return () => h('a', { href: props.to }, slots.default?.())
  }
})

function mountConnect(options: {
  linkFailure?: string
  props?: Record<string, unknown>
} = {}) {
  const wallets = ref([{ name: WALLET, capabilities: { signIn: true } }])
  const selectedWallet = ref<{ name: string } | null>(null)
  const selectWallet = vi.fn((wallet: { name: string } | null) => {
    selectedWallet.value = wallet
  })
  const connect = vi.fn(async () => {})
  const noteWalletPick = vi.fn()
  const connectAndLink = vi.fn(async () => false)
  const linkingStub = vi.fn(() => ({
    signedIn: ref(true),
    publicKey: ref<string | null>(null),
    connected: ref(false),
    canSignIn: ref(true),
    signing: ref(false),
    switchNeeded: ref(false),
    linking: ref(false),
    linkFailure: ref(options.linkFailure ?? ''),
    linkWalletNow: vi.fn(),
    noteWalletPick,
    connectAndLink
  }))

  vi.stubGlobal('ref', ref)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('watch', watch)
  vi.stubGlobal('nextTick', nextTick)
  vi.stubGlobal('onMounted', onMounted)
  vi.stubGlobal('onUnmounted', onUnmounted)
  vi.stubGlobal('useAuth', () => ({ user: ref({ wallet: null }) }))
  vi.stubGlobal('useSolanaWallets', () => ({ wallets, selectedWallet, selectWallet }))
  vi.stubGlobal('useSolanaWallet', () => ({
    publicKey: ref<string | null>(null),
    connected: ref(false),
    connecting: ref(false),
    connect,
    canConnect: ref(true),
    retryAutoConnect: vi.fn(async () => false)
  }))
  vi.stubGlobal('useWalletDisconnect', () => ({
    disconnecting: ref(false),
    failure: ref(''),
    blocked: ref(false),
    disconnectNow: vi.fn()
  }))
  vi.stubGlobal('useWalletReturnNotice', () => ({
    lost: ref(false),
    forget: vi.fn()
  }))
  vi.stubGlobal('useWalletLinking', linkingStub)

  const wrapper = mount(WalletConnect, {
    props: options.props,
    global: {
      stubs: {
        UButton: UButtonStub,
        UAlert: UAlertStub,
        UBadge: UBadgeStub,
        NuxtLink: NuxtLinkStub
      },
      mocks: { $t: (key: string) => key }
    }
  })
  return { wrapper, connect, noteWalletPick, connectAndLink, linkingStub }
}

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('WalletConnect linking', () => {
  it('tells the shared link flow about a pick and lets it connect-and-link', async () => {
    const { wrapper, noteWalletPick, connectAndLink, connect } = mountConnect()

    const button = wrapper.findAll('button').find(node => node.text() === WALLET)!
    await button.trigger('click')
    await new Promise(resolve => setTimeout(resolve, 0))

    expect(noteWalletPick).toHaveBeenCalledOnce()
    expect(connectAndLink).toHaveBeenCalledWith(expect.objectContaining({ name: WALLET }))
    // The shared flow left this wallet to the plain connect.
    expect(connect).toHaveBeenCalledOnce()
    wrapper.unmount()
  })

  it('starts no link flow when the page owns linking', async () => {
    const pageConnectWith = vi.fn(async () => false)
    const { wrapper, connect, noteWalletPick, connectAndLink, linkingStub } = mountConnect({
      props: { hideLink: true, connectWith: pageConnectWith }
    })

    expect(linkingStub).not.toHaveBeenCalled()

    const button = wrapper.findAll('button').find(node => node.text() === WALLET)!
    await button.trigger('click')
    await new Promise(resolve => setTimeout(resolve, 0))

    expect(pageConnectWith).toHaveBeenCalledWith(expect.objectContaining({ name: WALLET }))
    expect(noteWalletPick).not.toHaveBeenCalled()
    expect(connectAndLink).not.toHaveBeenCalled()
    expect(connect).toHaveBeenCalledOnce()
    wrapper.unmount()
  })

  it('shows a link failure from the shared flow', () => {
    const { wrapper } = mountConnect({ linkFailure: 'The user rejected the request.' })

    expect(wrapper.find('[data-alert-title="profile.linkFailureTitle"]').text())
      .toContain('The user rejected the request.')
    wrapper.unmount()
  })
})
