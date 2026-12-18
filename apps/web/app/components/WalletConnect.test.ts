// @vitest-environment happy-dom
import { mount } from '@vue/test-utils'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { computed, defineComponent, h, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import WalletConnect from './WalletConnect.vue'
import { readLastWallet, rememberedFirst, writeLastWallet } from '~/utils/lastWallet'
import { walletBrowserLink } from '~/utils/walletBrowserLinks'

const WALLET = 'Phantom'

/** Relayed signing (plan 0022), off unless a test turns it on. */
const relay = vi.hoisted(() => ({ on: false, connect: vi.fn() }))
vi.mock('~/composables/useLinkWallet', () => ({
  relayedWalletSigningOn: () => relay.on,
  linkWalletFor: (wallet: { name: string, source?: string } | null) =>
    relay.on && wallet?.source === 'deep-link' ? { id: wallet.name.toLowerCase() } : null,
  useLinkWallet: () => ({ connect: relay.connect })
}))

const UButtonStub = defineComponent({
  props: {
    label: { type: String, default: '' },
    to: { type: String, default: undefined }
  },
  emits: ['click'],
  setup(props, { emit }) {
    return () => h('button', {
      'data-to': props.to,
      'onClick': (event: MouseEvent) => emit('click', event)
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

type StubWallet = { name: string, source?: string, capabilities?: Record<string, boolean> }

function mountConnect(options: {
  homeScreenApp?: boolean
  linkFailure?: string
  props?: Record<string, unknown>
  wallets?: StubWallet[]
} = {}) {
  const wallets = ref<StubWallet[]>(options.wallets ?? [{ name: WALLET, capabilities: { signIn: true } }])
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
  vi.stubGlobal('readLastWallet', readLastWallet)
  vi.stubGlobal('writeLastWallet', writeLastWallet)
  vi.stubGlobal('rememberedFirst', rememberedFirst)
  vi.stubGlobal('walletBrowserLink', walletBrowserLink)
  vi.stubGlobal('detectIosHomeScreenApp', () => options.homeScreenApp ?? false)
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

describe('WalletConnect wallet list', () => {
  const IPHONE_APPS = ['Phantom', 'Solflare', 'Backpack'].map(name => ({ name, source: 'deep-link' }))

  it('on an iPhone browser, lists the wallet apps under one heading', () => {
    const { wrapper } = mountConnect({ wallets: IPHONE_APPS })

    const buttons = wrapper.findAll('button')
    expect(buttons.map(node => node.text())).toEqual(['Phantom', 'Solflare', 'Backpack'])
    expect(buttons.every(node => node.attributes('data-to') === undefined)).toBe(true)
    expect(wrapper.text()).toContain('wallet.connectTitle')
    wrapper.unmount()
  })

  it('inside a wallet browser, shows only the wallet that is there', () => {
    const { wrapper } = mountConnect({
      wallets: [{ name: 'Solflare', capabilities: { signIn: true } }, ...IPHONE_APPS]
    })

    const buttons = wrapper.findAll('button')
    expect(buttons.map(node => node.text())).toEqual(['Solflare'])
    expect(buttons[0]!.attributes('data-to')).toBeUndefined()
    expect(wrapper.text()).not.toContain('wallet.connectTitle')
    wrapper.unmount()
  })
})

describe('WalletConnect remembered wallet', () => {
  const IPHONE_APPS = ['Phantom', 'Solflare', 'Backpack'].map(name => ({ name, source: 'deep-link' }))

  afterEach(() => {
    localStorage.clear()
  })

  it('on an iPhone browser, shows the wallet picked last time and folds the rest', async () => {
    localStorage.setItem('payvand.last-wallet.v1', 'Solflare')
    const { wrapper } = mountConnect({ wallets: IPHONE_APPS })
    await nextTick()

    expect(wrapper.findAll('button').map(node => node.text())).toEqual(['Solflare', 'wallet.otherWallets'])

    await wrapper.findAll('button').at(1)!.trigger('click')
    expect(wrapper.findAll('button').map(node => node.text())).toEqual(['Solflare', 'Phantom', 'Backpack'])
    wrapper.unmount()
  })

  it('remembers the wallet picked', async () => {
    const { wrapper } = mountConnect({ wallets: IPHONE_APPS })

    await wrapper.findAll('button').at(1)!.trigger('click')

    expect(localStorage.getItem('payvand.last-wallet.v1')).toBe('Solflare')
    wrapper.unmount()
  })

  it('with nothing remembered, lists every wallet', async () => {
    const { wrapper } = mountConnect({ wallets: IPHONE_APPS })
    await nextTick()

    expect(wrapper.findAll('button').map(node => node.text())).toEqual(['Phantom', 'Solflare', 'Backpack'])
    wrapper.unmount()
  })
})

describe('WalletConnect in the installed iPhone app', () => {
  const IPHONE_APPS = ['Phantom', 'Solflare'].map(name => ({ name, source: 'deep-link' }))

  afterEach(() => {
    localStorage.clear()
  })

  it('hands a picked wallet to the page instead of connecting it', async () => {
    const handOff = vi.fn(async () => {})
    const { wrapper, connect, connectAndLink } = mountConnect({
      homeScreenApp: true,
      wallets: IPHONE_APPS,
      props: { hideLink: true, handOff }
    })
    await nextTick()

    expect(wrapper.text()).toContain('wallet.finishInWallet')
    await wrapper.findAll('button').find(node => node.text() === 'Solflare')!.trigger('click')
    await new Promise(resolve => setTimeout(resolve, 0))

    expect(handOff).toHaveBeenCalledWith(expect.objectContaining({ name: 'Solflare' }))
    expect(connect).not.toHaveBeenCalled()
    expect(connectAndLink).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('without a page hand-off, reopens this page in the wallet', async () => {
    const assign = vi.fn()
    vi.stubGlobal('location', { ...window.location, href: 'https://payvand.app/budget', origin: 'https://payvand.app', assign })
    const { wrapper, connect } = mountConnect({ homeScreenApp: true, wallets: IPHONE_APPS })
    await nextTick()

    await wrapper.findAll('button').find(node => node.text() === 'Phantom')!.trigger('click')
    await new Promise(resolve => setTimeout(resolve, 0))

    expect(assign).toHaveBeenCalledWith(expect.stringContaining('https://phantom.com/ul/browse/'))
    expect(connect).not.toHaveBeenCalled()
    wrapper.unmount()
  })
})

describe('WalletConnect with relayed signing', () => {
  const IPHONE_APPS = ['Phantom', 'Solflare'].map(name => ({ name, source: 'deep-link' }))

  afterEach(() => {
    relay.on = false
    relay.connect.mockReset()
    localStorage.clear()
  })

  it('connects a wallet app in place instead of handing it off', async () => {
    relay.on = true
    relay.connect.mockResolvedValue('address')
    const handOff = vi.fn(async () => {})
    const { wrapper, connect } = mountConnect({
      homeScreenApp: true,
      wallets: IPHONE_APPS,
      props: { hideLink: true, handOff }
    })
    await nextTick()

    await wrapper.findAll('button').find(node => node.text() === 'Solflare')!.trigger('click')
    await new Promise(resolve => setTimeout(resolve, 0))

    expect(relay.connect).toHaveBeenCalledWith(expect.objectContaining({ name: 'Solflare' }))
    expect(handOff).not.toHaveBeenCalled()
    expect(connect).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('offers the handoff when the relayed connect fails', async () => {
    relay.on = true
    relay.connect.mockRejectedValue(Object.assign(new Error('expired'), { code: 'WALLET_FAILURE' }))
    const handOff = vi.fn(async () => {})
    const { wrapper } = mountConnect({
      homeScreenApp: true,
      wallets: IPHONE_APPS,
      props: { hideLink: true, handOff }
    })
    await nextTick()

    await wrapper.findAll('button').find(node => node.text() === 'Phantom')!.trigger('click')
    await new Promise(resolve => setTimeout(resolve, 0))

    expect(wrapper.find('[data-alert-title="wallet.linkConnectFailed"]').exists()).toBe(true)
    await wrapper.findAll('button').find(node => node.text() === 'wallet.finishInWalletInstead')!.trigger('click')
    expect(handOff).toHaveBeenCalledWith(expect.objectContaining({ name: 'Phantom' }))
    wrapper.unmount()
  })

  it('says nothing when the person cancels in the wallet', async () => {
    relay.on = true
    relay.connect.mockRejectedValue(Object.assign(new Error('cancelled'), { code: 'USER_REJECTED' }))
    const { wrapper } = mountConnect({ homeScreenApp: true, wallets: IPHONE_APPS, props: { hideLink: true } })
    await nextTick()

    await wrapper.findAll('button').find(node => node.text() === 'Phantom')!.trigger('click')
    await new Promise(resolve => setTimeout(resolve, 0))

    expect(wrapper.find('[data-alert-title="wallet.linkConnectFailed"]').exists()).toBe(false)
    wrapper.unmount()
  })
})
