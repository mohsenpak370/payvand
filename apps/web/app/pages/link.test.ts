// @vitest-environment happy-dom
import { mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, defineComponent, h, nextTick, onMounted, ref, watch } from 'vue'
import Link from './link.vue'
import { useWalletSignIn } from '~/composables/useWalletSignIn'

/**
 * A mobile wallet opens this page while its own app is still in front, so the
 * page is hidden then. The signature request must wait for the page to come
 * back, or the mobile wallet adapter reports no wallet installed. The proof is
 * a sign-in, and the ticket and its nonce go to the API together.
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
let solanaWallet: ReturnType<typeof ref<{ signIn?: unknown } | null>>
let walletSignInInput: ReturnType<typeof vi.fn>
let signIn: ReturnType<typeof vi.fn>
let linkWalletWithTicket: ReturnType<typeof vi.fn>

beforeEach(() => {
  connected = ref(true)
  publicKey = ref<string | null>(ADDRESS)
  solanaWallet = ref<{ signIn?: unknown } | null>({ signIn: vi.fn() })
  walletSignInInput = vi.fn(async () => ({
    purpose: 'link',
    expires_at: Math.floor(Date.now() / 1000) + 300,
    input: { nonce: 'nonce-1' }
  }))
  signIn = vi.fn(async () => ({
    account: { address: ADDRESS },
    signedMessage: new Uint8Array([2]),
    signature: new Uint8Array([1])
  }))
  linkWalletWithTicket = vi.fn(async () => {})

  vi.stubGlobal('ref', ref)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('watch', watch)
  vi.stubGlobal('nextTick', nextTick)
  vi.stubGlobal('onMounted', onMounted)
  vi.stubGlobal('useI18n', () => ({ t: (key: string) => key }))
  vi.stubGlobal('useSeoMeta', () => {})
  vi.stubGlobal('useRoute', () => ({ query: { ticket: TICKET } }))
  vi.stubGlobal('useWalletAuth', () => ({
    walletSignInInput,
    linkWalletWithTicket
  }))
  vi.stubGlobal('useSolanaWallet', () => ({
    publicKey,
    connected,
    wallet: solanaWallet
  }))
  vi.stubGlobal('useSolanaSignIn', () => ({ signIn, loading: ref(false) }))
  vi.stubGlobal('useWalletSignIn', useWalletSignIn)
  vi.stubGlobal('apiErrorMessage', (error: unknown, fallback: string) =>
    error instanceof Error ? error.message : fallback
  )
  vi.stubGlobal('encodeBase58', () => 'signature')
})

afterEach(() => {
  vi.unstubAllGlobals()
  setVisibility('visible')
})

describe('link wallet flow', () => {
  it('waits for the page to become visible before asking for the sign-in', async () => {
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

    expect(signIn).not.toHaveBeenCalled()
    expect(linkWalletWithTicket).not.toHaveBeenCalled()

    setVisibility('visible')
    document.dispatchEvent(new Event('visibilitychange'))

    await vi.waitFor(() => expect(linkWalletWithTicket).toHaveBeenCalled())
    expect(signIn).toHaveBeenCalledWith({ nonce: 'nonce-1' })
    expect(linkWalletWithTicket).toHaveBeenCalledWith(TICKET, ADDRESS, 'signature', 'nonce-1')
    wrapper.unmount()
  })
})
