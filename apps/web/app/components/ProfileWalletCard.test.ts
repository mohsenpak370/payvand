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
  setup: () => () => h('div')
})

const NuxtLinkStub = defineComponent({
  props: { to: { type: String, default: '' } },
  setup(props, { slots }) {
    return () => h('a', { href: props.to }, slots.default?.())
  }
})

function mountBlocked() {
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
      canSignMessage: true,
      connecting: false,
      signing: false,
      linking: false,
      linkFailure: '',
      unlinkFailure: '',
      unlinking: false,
      unlinkBlock: 'blocked'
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

describe('ProfileWalletCard blocked disconnect', () => {
  it('hides the allowance warning on load', () => {
    const wrapper = mountBlocked()

    expect(wrapper.find(WARNING).exists()).toBe(false)
  })

  it('shows the allowance warning below the disconnect button after a click', async () => {
    const wrapper = mountBlocked()
    const button = wrapper.get('button')

    await button.trigger('click')

    const warning = wrapper.get(WARNING)
    const elements = Array.from(wrapper.element.querySelectorAll('button, [data-alert-title]'))
    expect(elements.indexOf(button.element)).toBeLessThan(elements.indexOf(warning.element))
  })
})
