// @vitest-environment happy-dom
import { mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, defineComponent, h, nextTick, ref, watch } from 'vue'
import Link from './link.vue'

/**
 * A mobile wallet opens this page while its own app is still in front, so the
 * page is hidden then. The signature request must wait for the page to come
 * back, or the mobile wallet adapter reports no wallet installed.
 */

const ADDRESS = '9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin'
const TICKET = 'one-time-ticket'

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
let canSignMessage: ReturnType<typeof ref<boolean>>
let walletChallenge: ReturnType<typeof vi.fn>
let signMessage: ReturnType<typeof vi.fn>
let linkWalletWithTicket: ReturnType<typeof vi.fn>

beforeEach(() => {
  connected = ref(true)
  publicKey = ref<string | null>(ADDRESS)
  canSignMessage = ref(true)
  walletChallenge = vi.fn(async () => ({ message: 'link wallet' }))
  signMessage = vi.fn(async () => ({ signature: new Uint8Array([1]) }))
  linkWalletWithTicket = vi.fn(async () => {})

  vi.stubGlobal('ref', ref)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('watch', watch)
  vi.stubGlobal('nextTick', nextTick)
  vi.stubGlobal('useI18n', () => ({ t: (key: string) => key }))
  vi.stubGlobal('useSeoMeta', () => {})
  vi.stubGlobal('useRoute', () => ({ query: { ticket: TICKET } }))
  vi.stubGlobal('useAuth', () => ({
    walletChallenge,
    linkWalletWithTicket
  }))
  vi.stubGlobal('useSolanaWallet', () => ({
    publicKey,
    connected,
    canSignMessage
  }))
  vi.stubGlobal('useSolanaSignMessage', () => ({
    execute: signMessage
  }))
  vi.stubGlobal('apiErrorMessage', (error: unknown, fallback: string) =>
    error instanceof Error ? error.message : fallback
  )
  vi.stubGlobal('base58Encode', () => 'signature')
})

afterEach(() => {
  vi.unstubAllGlobals()
  setVisibility('visible')
})

describe('link wallet flow', () => {
  it('waits for the page to become visible before asking for the signature', async () => {
    setVisibility('hidden')
    const wrapper = mount(Link, {
      global: {
        stubs: {
          UPageSection: {
            props: ['title', 'description'],
            setup(_, { slots }) {
              return () => h('section', slots.default?.())
            }
          },
          UAlert: Stub,
          UCard: Stub,
          WalletConnect: Stub
        },
        mocks: {
          $t: (key: string) => key
        }
      }
    })
    await nextTick()
    await new Promise(resolve => setTimeout(resolve, 0))

    expect(walletChallenge).not.toHaveBeenCalled()
    expect(signMessage).not.toHaveBeenCalled()
    expect(linkWalletWithTicket).not.toHaveBeenCalled()

    setVisibility('visible')
    document.dispatchEvent(new Event('visibilitychange'))

    await vi.waitFor(() => expect(linkWalletWithTicket).toHaveBeenCalled())
    expect(walletChallenge).toHaveBeenCalledWith(ADDRESS, 'link')
    expect(signMessage).toHaveBeenCalled()
    expect(linkWalletWithTicket).toHaveBeenCalledWith(TICKET, ADDRESS, 'signature')
    wrapper.unmount()
  })
})
