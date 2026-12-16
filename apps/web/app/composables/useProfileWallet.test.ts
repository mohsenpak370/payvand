// @vitest-environment happy-dom
import { computed, effectScope, nextTick, ref, watch } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { useProfileWallet } from './useProfileWallet'
import { useWalletSignIn } from './useWalletSignIn'
import { MOBILE_WALLET_ADAPTER_NAME, walletNeedsTapPerRequest, walletSignsInOnConnect } from '~/utils/mobileWalletAdapter'

const ADDRESS = '9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin'

let connected: ReturnType<typeof ref<boolean>>
let publicKey: ReturnType<typeof ref<string | null>>
let solanaWallet: ReturnType<typeof ref<{ signIn?: unknown } | null>>
let linkWallet: ReturnType<typeof vi.fn>
let selectedWallet: ReturnType<typeof ref<{ name: string } | null>>
let walletSignInInput: ReturnType<typeof vi.fn>
let signIn: ReturnType<typeof vi.fn>

const MWA = { name: MOBILE_WALLET_ADAPTER_NAME, capabilities: { signIn: true } }
const SIGN_IN_INPUT = {
  domain: 'localhost:3000',
  statement: 'Link this wallet to your Payvand account.',
  uri: 'http://localhost:3000',
  version: '1',
  nonce: 'nonce-1'
}

beforeEach(() => {
  connected = ref(false)
  publicKey = ref<string | null>(null)
  solanaWallet = ref<{ signIn?: unknown } | null>({ signIn: vi.fn() })
  linkWallet = vi.fn(async () => {})
  selectedWallet = ref<{ name: string } | null>(null)
  walletSignInInput = vi.fn(async () => ({
    purpose: 'link',
    expires_at: Math.floor(Date.now() / 1000) + 300,
    input: SIGN_IN_INPUT
  }))
  signIn = vi.fn(async () => {
    // The wallet is connected once it signs in.
    connected.value = true
    publicKey.value = ADDRESS
    return { account: { address: ADDRESS }, signedMessage: new Uint8Array([2]), signature: new Uint8Array([1]) }
  })

  vi.stubGlobal('ref', ref)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('watch', watch)
  vi.stubGlobal('useI18n', () => ({ t: (key: string) => key }))
  vi.stubGlobal('useRoute', () => ({ query: {} }))
  vi.stubGlobal('useWalletAuth', () => ({
    linkWallet,
    walletSignInInput,
    walletLinkTicket: vi.fn()
  }))
  vi.stubGlobal('useSolanaSignIn', () => ({ signIn, loading: ref(false) }))
  vi.stubGlobal('useWalletSignIn', useWalletSignIn)
  vi.stubGlobal('walletSignsInOnConnect', walletSignsInOnConnect)
  vi.stubGlobal('useSolanaWallet', () => ({
    connected,
    publicKey,
    connecting: ref(false),
    wallet: solanaWallet
  }))
  vi.stubGlobal('useSolanaWallets', () => ({ selectedWallet }))
  vi.stubGlobal('walletNeedsTapPerRequest', walletNeedsTapPerRequest)
  vi.stubGlobal('useWalletDisconnect', () => ({
    disconnecting: ref(false),
    failure: ref(''),
    blocked: ref(false),
    disconnectNow: vi.fn()
  }))
  vi.stubGlobal('apiErrorMessage', (error: unknown, fallback: string) =>
    error instanceof Error ? error.message : fallback
  )
  vi.stubGlobal('encodeBase58', () => 'signature')
  vi.stubGlobal('walletBrowserLink', () => null)
})

afterEach(() => {
  vi.unstubAllGlobals()
  Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true })
})

describe('useProfileWallet auto-link', () => {
  it('waits for the page to be visible before asking for the link sign-in', async () => {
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

    expect(signIn).not.toHaveBeenCalled()

    Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true })
    document.dispatchEvent(new Event('visibilitychange'))
    await nextTick()

    await vi.waitFor(() => expect(linkWallet).toHaveBeenCalledWith(ADDRESS, 'signature', 'nonce-1'))
    expect(signIn).toHaveBeenCalledWith(SIGN_IN_INPUT)
    scope.stop()
  })

  it('leaves the Mobile Wallet Adapter sign-in to the link button', async () => {
    // Android opens the wallet only from a tap, and the connect's tap is spent.
    selectedWallet.value = { name: MOBILE_WALLET_ADAPTER_NAME }
    const scope = effectScope()
    const wallet = scope.run(() => useProfileWallet({
      linkedWallet: ref(null),
      onWalletChanged: async () => {}
    }))!

    wallet.noteWalletPick()
    connected.value = true
    publicKey.value = ADDRESS
    await nextTick()
    await Promise.resolve()

    expect(signIn).not.toHaveBeenCalled()

    // The button's own tap links it.
    await wallet.linkWalletNow()
    expect(signIn).toHaveBeenCalledTimes(1)
    expect(linkWallet).toHaveBeenCalledWith(ADDRESS, 'signature', 'nonce-1')
    scope.stop()
  })
})

describe('useProfileWallet one-visit link', () => {
  function mountWallet(linked: string | null = null) {
    const onWalletChanged = vi.fn(async () => {})
    const scope = effectScope()
    const wallet = scope.run(() => useProfileWallet({
      linkedWallet: ref(linked),
      onWalletChanged
    }))!
    return { wallet, scope, onWalletChanged }
  }

  it('connects and links an Android wallet in the tap that picks it', async () => {
    const { wallet, scope, onWalletChanged } = mountWallet()
    // The fields are ready before the tap.
    await vi.waitFor(() => expect(walletSignInInput).toHaveBeenCalledTimes(1))
    await new Promise(resolve => setTimeout(resolve, 0))

    wallet.noteWalletPick()
    selectedWallet.value = MWA
    expect(await wallet.connectAndLink(MWA)).toBe(true)

    expect(signIn).toHaveBeenCalledWith(SIGN_IN_INPUT)
    expect(linkWallet).toHaveBeenCalledWith(ADDRESS, 'signature', 'nonce-1')
    expect(onWalletChanged).toHaveBeenCalled()
    // Spent the prepared fields rather than fetching inside the tap; the one
    // further fetch readies the next set, since this test's account stays
    // unlinked.
    expect(walletSignInInput).toHaveBeenCalledTimes(2)
    // The connect that sign-in made does not ask for a second signature.
    await nextTick()
    expect(signIn).toHaveBeenCalledTimes(1)
    expect(wallet.linkFailure.value).toBe('')
    scope.stop()
  })

  it('shows the failure when the wallet refuses, and has new fields ready', async () => {
    signIn.mockRejectedValueOnce(new Error('The user rejected the request.'))
    const { wallet, scope } = mountWallet()

    expect(await wallet.connectAndLink(MWA)).toBe(true)
    expect(linkWallet).not.toHaveBeenCalled()
    expect(wallet.linkFailure.value).toBe('The user rejected the request.')
    expect(wallet.linking.value).toBe(false)
    await vi.waitFor(() => expect(walletSignInInput.mock.calls.length).toBeGreaterThanOrEqual(2))
    scope.stop()
  })

  it('leaves other wallets, a linked account and a refused API to the plain connect', async () => {
    const extension = { name: 'Phantom', capabilities: { signIn: true } }
    const noSignIn = { name: MOBILE_WALLET_ADAPTER_NAME, capabilities: { signIn: false } }

    const fresh = mountWallet()
    expect(await fresh.wallet.connectAndLink(extension)).toBe(false)
    expect(await fresh.wallet.connectAndLink(noSignIn)).toBe(false)
    fresh.scope.stop()

    const linked = mountWallet(ADDRESS)
    expect(await linked.wallet.connectAndLink(MWA)).toBe(false)
    linked.scope.stop()

    walletSignInInput.mockRejectedValue(new Error('A wallet sign-in can only be asked for from Payvand itself.'))
    const refused = mountWallet()
    expect(await refused.wallet.connectAndLink(MWA)).toBe(false)
    refused.scope.stop()

    expect(signIn).not.toHaveBeenCalled()
    expect(linkWallet).not.toHaveBeenCalled()
  })

  it('swallows a second tap while the first is still linking', async () => {
    let finish: () => void = () => {}
    signIn.mockImplementationOnce(() => new Promise((resolve) => {
      finish = () => resolve({ account: { address: ADDRESS }, signedMessage: new Uint8Array([2]), signature: new Uint8Array([1]) })
    }))
    const { wallet, scope } = mountWallet()

    const first = wallet.connectAndLink(MWA)
    // Handled, so the wallet list must not start a plain connect over it.
    expect(await wallet.connectAndLink(MWA)).toBe(true)
    await vi.waitFor(() => expect(signIn).toHaveBeenCalledTimes(1))
    finish()
    expect(await first).toBe(true)
    expect(signIn).toHaveBeenCalledTimes(1)
    expect(linkWallet).toHaveBeenCalledTimes(1)
    scope.stop()
  })

  it('keeps no fields once the wallet is linked and nothing waits to replace it', async () => {
    const { scope } = mountWallet(ADDRESS)
    await new Promise(resolve => setTimeout(resolve, 0))
    expect(walletSignInInput).not.toHaveBeenCalled()

    // A different wallet connected: switching needs a sign-in, so get one ready.
    connected.value = true
    publicKey.value = '7EcDhSYGxXyscszYEp35KHN8vvw3svAuLKTzXwCFLtV'
    await vi.waitFor(() => expect(walletSignInInput).toHaveBeenCalledTimes(1))
    scope.stop()
  })

  it('does not link a wallet that cannot sign in', async () => {
    solanaWallet.value = {}
    const { wallet, scope } = mountWallet()
    wallet.noteWalletPick()
    connected.value = true
    publicKey.value = ADDRESS
    await nextTick()
    await Promise.resolve()
    expect(wallet.canSignIn.value).toBe(false)
    expect(signIn).not.toHaveBeenCalled()
    expect(linkWallet).not.toHaveBeenCalled()
    scope.stop()
  })
})
