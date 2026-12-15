// @vitest-environment happy-dom
import { computed, effectScope, nextTick, ref, watch } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { useProfileWallet } from './useProfileWallet'

/**
 * A mobile wallet answers a connect while its own app is in front, so the page
 * is hidden. The link signature must wait for the page to come back, or the
 * mobile wallet adapter thinks no wallet is installed.
 */

const ADDRESS = '9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin'

let connected: ReturnType<typeof ref<boolean>>
let publicKey: ReturnType<typeof ref<string | null>>
let canSignMessage: ReturnType<typeof ref<boolean>>
let signMessage: ReturnType<typeof vi.fn>
let walletChallenge: ReturnType<typeof vi.fn>
let linkWallet: ReturnType<typeof vi.fn>

beforeEach(() => {
  connected = ref(false)
  publicKey = ref<string | null>(null)
  canSignMessage = ref(true)
  signMessage = vi.fn(async () => ({ signature: new Uint8Array([1]) }))
  walletChallenge = vi.fn(async () => ({ message: 'link this wallet' }))
  linkWallet = vi.fn(async () => {})

  vi.stubGlobal('ref', ref)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('watch', watch)
  vi.stubGlobal('useI18n', () => ({ t: (key: string) => key }))
  vi.stubGlobal('useRoute', () => ({ query: {} }))
  vi.stubGlobal('useAuth', () => ({
    walletChallenge,
    linkWallet,
    walletLinkTicket: vi.fn()
  }))
  vi.stubGlobal('useSolanaWallet', () => ({ connected, publicKey, connecting: ref(false), canSignMessage }))
  vi.stubGlobal('useSolanaSignMessage', () => ({ execute: signMessage, loading: ref(false) }))
  vi.stubGlobal('useSolanaWallets', () => ({ selectedWallet: ref(null) }))
  vi.stubGlobal('useWalletDisconnect', () => ({
    disconnecting: ref(false),
    failure: ref(''),
    disconnectNow: vi.fn()
  }))
  vi.stubGlobal('apiErrorMessage', (error: unknown, fallback: string) =>
    error instanceof Error ? error.message : fallback
  )
  vi.stubGlobal('base58Encode', () => 'signature')
  vi.stubGlobal('walletBrowserLink', () => null)
})

afterEach(() => {
  vi.unstubAllGlobals()
  Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true })
})

describe('useProfileWallet auto-link', () => {
  it('waits for the page to be visible before asking for the link signature', async () => {
    Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true })
    const scope = effectScope()
    const wallet = scope.run(() => useProfileWallet({
      linkedWallet: ref(null),
      onWalletChanged: async () => {}
    }))!

    wallet.noteWalletPick()
    // The mobile wallet's connect answer arrives while its app is still open.
    connected.value = true
    publicKey.value = ADDRESS
    await nextTick()

    expect(walletChallenge).not.toHaveBeenCalled()
    expect(signMessage).not.toHaveBeenCalled()

    Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true })
    document.dispatchEvent(new Event('visibilitychange'))
    await nextTick()

    await vi.waitFor(() => expect(linkWallet).toHaveBeenCalled())
    expect(walletChallenge).toHaveBeenCalledWith(ADDRESS, 'link')
    expect(signMessage).toHaveBeenCalled()
    scope.stop()
  })
})
