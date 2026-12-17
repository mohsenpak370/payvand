// @vitest-environment happy-dom
import { computed, effectScope, nextTick, ref, watch } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi, type Mock } from 'vitest'
import { useWalletLinking } from './useWalletLinking'
import { useWalletSignIn } from './useWalletSignIn'
import { MOBILE_WALLET_ADAPTER_NAME, walletNeedsTapPerRequest, walletSignsInOnConnect } from '~/utils/mobileWalletAdapter'

const ADDRESS = '9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin'
const OTHER = '7EcDhSYGxXyscszYEp35KHN8vvw3svAuLKTzXwCFLtV'

let connected: ReturnType<typeof ref<boolean>>
let publicKey: ReturnType<typeof ref<string | null>>
let solanaWallet: ReturnType<typeof ref<{ signIn?: unknown } | null>>
let linkWallet: ReturnType<typeof vi.fn>
let selectedWallet: ReturnType<typeof ref<{ name: string } | null>>
let walletSignInInput: ReturnType<typeof vi.fn>
let signIn: Mock<(input: unknown) => Promise<unknown>>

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
  solanaWallet = ref<{ signIn?: unknown } | null>({ signIn: (input: unknown) => signIn(input) })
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
  vi.stubGlobal('useWalletAuth', () => ({
    linkWallet,
    walletSignInInput,
    walletLinkTicket: vi.fn()
  }))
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
  vi.stubGlobal('apiErrorMessage', (error: unknown, fallback: string) =>
    error instanceof Error ? error.message : fallback
  )
  vi.stubGlobal('encodeBase58', () => 'signature')
})

afterEach(() => {
  vi.unstubAllGlobals()
  Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true })
})

function mountLinking(options: {
  linked?: string | null
  enabled?: boolean
  onLinked?: () => Promise<void>
} = {}) {
  const linkedWallet = ref<string | null>(options.linked ?? null)
  const enabled = ref(options.enabled ?? true)
  const onLinked = options.onLinked ?? vi.fn(async () => {})
  const scope = effectScope()
  const linking = scope.run(() => useWalletLinking({
    linkedWallet,
    enabled,
    onLinked
  }))!
  return { linking, scope, linkedWallet, enabled, onLinked }
}

describe('useWalletLinking on any signed-in page', () => {
  it('links a wallet picked here once it connects', async () => {
    const { linking, scope, onLinked } = mountLinking()

    linking.noteWalletPick()
    connected.value = true
    publicKey.value = ADDRESS
    await nextTick()

    await vi.waitFor(() => expect(linkWallet).toHaveBeenCalledWith(ADDRESS, 'signature', 'nonce-1'))
    expect(signIn).toHaveBeenCalledWith(SIGN_IN_INPUT)
    expect(onLinked).toHaveBeenCalled()
    scope.stop()
  })

  it('does not link a wallet that reconnects without a pick', async () => {
    const { scope } = mountLinking()

    connected.value = true
    publicKey.value = ADDRESS
    await nextTick()
    await Promise.resolve()

    expect(signIn).not.toHaveBeenCalled()
    expect(linkWallet).not.toHaveBeenCalled()
    scope.stop()
  })

  it('does nothing when no account is signed in', async () => {
    const { linking, scope } = mountLinking({ enabled: false })

    linking.noteWalletPick()
    connected.value = true
    publicKey.value = ADDRESS
    await nextTick()
    await Promise.resolve()

    expect(await linking.connectAndLink(MWA)).toBe(false)
    expect(walletSignInInput).not.toHaveBeenCalled()
    expect(linkWallet).not.toHaveBeenCalled()
    scope.stop()
  })

  it('does not replace an already linked wallet on a pick', async () => {
    const { linking, scope } = mountLinking({ linked: ADDRESS })

    linking.noteWalletPick()
    connected.value = true
    publicKey.value = OTHER
    await nextTick()
    await Promise.resolve()

    expect(linking.switchNeeded.value).toBe(true)
    expect(signIn).not.toHaveBeenCalled()
    expect(linkWallet).not.toHaveBeenCalled()
    scope.stop()
  })
})
