// @vitest-environment happy-dom
import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { defineComponent, h } from 'vue'
import ProfileWalletCard from './ProfileWalletCard.vue'

const WALLET = '9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin'

const UCardStub = defineComponent({
  setup(_, { slots }) {
    return () => h('div', [slots.header?.(), slots.default?.()])
  }
})

const UAlertStub = defineComponent({
  props: { title: { type: String, default: '' } },
  setup(props, { slots }) {
    return () => h('div', { 'data-alert-title': props.title }, [
      slots.default?.(),
      slots.description?.()
    ])
  }
})

const UButtonStub = defineComponent({
  props: {
    label: { type: String, default: '' },
    disabled: { type: Boolean, default: false }
  },
  emits: ['click'],
  setup(props, { emit }) {
    return () => h('button', {
      disabled: props.disabled,
      onClick: (event: MouseEvent) => emit('click', event)
    }, props.label)
  }
})

const UBadgeStub = defineComponent({
  setup(_, { slots }) {
    return () => h('span', slots.default?.())
  }
})

const WalletConnectStub = defineComponent({
  setup: () => () => h('div', { 'data-wallet-connect': '' })
})

const NuxtLinkStub = defineComponent({
  props: { to: { type: String, default: '' } },
  setup(props, { slots }) {
    return () => h('a', { href: props.to }, slots.default?.())
  }
})

function mountCard(overrides: {
  unlinkBlocked?: boolean
  unlinkFailure?: string
  linkedWallet?: string | null
  connected?: boolean
  publicKey?: string | null
} = {}) {
  return mount(ProfileWalletCard, {
    props: {
      linkedWallet: WALLET,
      showWelcome: false,
      switchNeeded: false,
      walletName: 'Phantom',
      canOpenInWallet: false,
      openingInWallet: false,
      connected: true,
      publicKey: WALLET,
      canSignIn: true,
      connecting: false,
      signing: false,
      linking: false,
      linkFailure: '',
      unlinkFailure: '',
      unlinkBlocked: false,
      unlinking: false,
      ...overrides
    },
    global: {
      stubs: {
        UCard: UCardStub,
        UAlert: UAlertStub,
        UButton: UButtonStub,
        UBadge: UBadgeStub,
        WalletConnect: WalletConnectStub,
        NuxtLink: NuxtLinkStub
      },
      mocks: {
        $t: (key: string) => key
      }
    }
  })
}

const WARNING = '[data-alert-title="profile.unlinkBlockedTitle"]'

describe('ProfileWalletCard disconnect', () => {
  it('emits disconnect when the button is clicked', async () => {
    const wrapper = mountCard()

    await wrapper.get('button').trigger('click')

    expect(wrapper.emitted('disconnect')).toHaveLength(1)
  })

  it('shows the allowance warning when the shared action blocks disconnect', () => {
    const wrapper = mountCard({
      unlinkBlocked: true,
      unlinkFailure: 'profile.unlinkBlocked'
    })

    expect(wrapper.find(WARNING).exists()).toBe(true)
    expect(wrapper.find('[data-alert-title="profile.unlinkFailureTitle"]').exists()).toBe(false)
  })
})

describe('ProfileWalletCard connect choices', () => {
  const CONNECT = '[data-wallet-connect]'

  it('hides them once a wallet is linked and no wallet is connected', () => {
    expect(mountCard({ connected: false, publicKey: null }).find(CONNECT).exists()).toBe(false)
  })

  it('shows them when nothing is linked yet', () => {
    const wrapper = mountCard({ linkedWallet: null, connected: false, publicKey: null })
    expect(wrapper.find(CONNECT).exists()).toBe(true)
  })
})
