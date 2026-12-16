// @vitest-environment happy-dom
import { computed, effectScope, ref } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi, type Mock } from 'vitest'
import { useWalletSignIn } from './useWalletSignIn'

const ADDRESS = '9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin'

let walletSignInInput: ReturnType<typeof vi.fn>
let signIn: Mock<(input: unknown) => Promise<unknown>>
let wallet: ReturnType<typeof ref<{ signIn?: unknown } | null>>
let nonce = 0

function issued(lifeSeconds: number) {
  nonce += 1
  return {
    purpose: 'link',
    expires_at: Math.floor(Date.now() / 1000) + lifeSeconds,
    input: { nonce: `nonce-${nonce}` }
  }
}

function setVisibility(state: 'visible' | 'hidden') {
  Object.defineProperty(document, 'visibilityState', { value: state, configurable: true })
}

/** Runs the composable in a scope, as a component would, so it can clean up. */
function mount() {
  const scope = effectScope()
  const api = scope.run(() => useWalletSignIn())!
  return { ...api, scope }
}

beforeEach(() => {
  nonce = 0
  walletSignInInput = vi.fn(async () => issued(300))
  signIn = vi.fn(async () => ({
    account: { address: ADDRESS },
    signedMessage: new Uint8Array([2]),
    signature: new Uint8Array([1])
  }))
  wallet = ref<{ signIn?: unknown } | null>({ signIn: (input: unknown) => signIn(input) })
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('useWalletAuth', () => ({ walletSignInInput }))
  vi.stubGlobal('useSolanaWallet', () => ({ wallet }))
  vi.stubGlobal('encodeBase58', () => 'signature')
})

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
  setVisibility('visible')
})

describe('useWalletSignIn', () => {
  it('knows whether the wallet can sign in at all', () => {
    const { canSignIn, scope } = mount()
    expect(canSignIn.value).toBe(true)
    wallet.value = {}
    expect(canSignIn.value).toBe(false)
    scope.stop()
  })

  it('proves with prepared fields, once, and has the next set fetched', async () => {
    const { prepare, prove, scope } = mount()
    await prepare('link')

    const proof = await prove('link')
    expect(signIn).toHaveBeenCalledWith({ nonce: 'nonce-1' })
    expect(proof).toEqual({ address: ADDRESS, signature: 'signature', nonce: 'nonce-1' })

    // The next tap finds a different set waiting, not the spent one.
    await vi.waitFor(() => expect(walletSignInInput).toHaveBeenCalledTimes(2))
    await new Promise(resolve => setTimeout(resolve, 0))
    await prove('link')
    expect(signIn).toHaveBeenLastCalledWith({ nonce: 'nonce-2' })
    scope.stop()
  })

  it('fetches again when the prepared fields are about to lapse', async () => {
    walletSignInInput.mockResolvedValueOnce(issued(30))
    const { prepare, prove, scope } = mount()
    await prepare('link')
    await prove('link')
    expect(signIn).not.toHaveBeenCalledWith({ nonce: 'nonce-1' })
    scope.stop()
  })

  it('refreshes the fields before they go stale, and stops once released', async () => {
    vi.useFakeTimers()
    const { prepare, release, scope } = mount()
    await prepare('link')
    expect(walletSignInInput).toHaveBeenCalledTimes(1)

    // 300 s of life, handed out until 90 s are left, fetched 15 s before that.
    await vi.advanceTimersByTimeAsync(194_000)
    expect(walletSignInInput).toHaveBeenCalledTimes(1)
    await vi.advanceTimersByTimeAsync(2_000)
    expect(walletSignInInput).toHaveBeenCalledTimes(2)

    release('link')
    await vi.advanceTimersByTimeAsync(600_000)
    expect(walletSignInInput).toHaveBeenCalledTimes(2)
    scope.stop()
  })

  it('tops up stale fields when the page comes back into view', async () => {
    vi.useFakeTimers()
    const { prepare, scope } = mount()
    await prepare('link')
    // The tab sat in the background: its refresh timer never ran, and the
    // fields aged past the point they are handed out.
    vi.setSystemTime(Date.now() + 250_000)

    setVisibility('visible')
    document.dispatchEvent(new Event('visibilitychange'))
    await vi.advanceTimersByTimeAsync(0)
    expect(walletSignInInput).toHaveBeenCalledTimes(2)
    scope.stop()
  })

  it('stops keeping fields when its scope ends', async () => {
    vi.useFakeTimers()
    const { prepare, scope } = mount()
    await prepare('link')
    scope.stop()
    await vi.advanceTimersByTimeAsync(600_000)
    expect(walletSignInInput).toHaveBeenCalledTimes(1)
  })

  it('throws the API failure from prove, and answers null to connectInput', async () => {
    walletSignInInput.mockRejectedValue(new Error('refused'))
    const { prove, connectInput, scope } = mount()
    await expect(prove('link')).rejects.toThrow('refused')
    expect(await connectInput('link')).toBeNull()
    scope.stop()
  })

  it('stops offering one-visit sign-in after a failure, but not after a cancel', async () => {
    signIn
      .mockRejectedValueOnce(Object.assign(new Error('User rejected the request.'), { code: 4001 }))
      .mockRejectedValueOnce(new Error('no sign in result'))
    const { connectInput, sign, prove, scope } = mount()

    await expect(sign((await connectInput('link'))!)).rejects.toThrow('User rejected')
    // A cancel says nothing about the wallet: the next pick tries again.
    const again = await connectInput('link')
    expect(again).not.toBeNull()

    await expect(sign(again!)).rejects.toThrow('no sign in result')
    // Anything else would fail the same way on every pick.
    expect(await connectInput('link')).toBeNull()
    // The link button still asks: there is no other proof to fall back to.
    await expect(prove('link')).resolves.toMatchObject({ address: ADDRESS })
    scope.stop()
  })

  it('signs in through the wallet itself, connected or not', async () => {
    // The wallet is picked but not connected: the sign-in is what connects it.
    // vue-solana's useSignIn refuses that case, so it must not be in the way.
    vi.stubGlobal('useSolanaSignIn', () => {
      throw new Error('useSolanaSignIn requires a connected wallet')
    })
    const { connectInput, sign, scope } = mount()
    const proof = await sign((await connectInput('link'))!)
    expect(signIn).toHaveBeenCalledWith({ nonce: 'nonce-1' })
    expect(proof).toEqual({ address: ADDRESS, signature: 'signature', nonce: 'nonce-1' })
    scope.stop()
  })

  it('does not give up on one-visit sign-in when no wallet was there to ask', async () => {
    const { connectInput, sign, scope } = mount()
    wallet.value = null
    await expect(sign((await connectInput('link'))!)).rejects.toThrow('cannot sign in')
    expect(signIn).not.toHaveBeenCalled()

    wallet.value = { signIn: (input: unknown) => signIn(input) }
    expect(await connectInput('link')).not.toBeNull()
    scope.stop()
  })
})
