import { getCurrentScope, onScopeDispose, ref, triggerRef } from 'vue'
import { createSolanaError, normalizeSolanaError } from '@vue-solana/nuxt/core'
import type { WalletPurpose, WalletSignInInput } from './useWalletAuth'
import { linkWalletFor, useLinkWallet, relayedWalletSigningOn } from './useLinkWallet'

/** What the API needs to check a sign-in: who signed, the signature, the nonce. */
export interface WalletSignInProof {
  address: string
  /** base58, as the API reads every wallet signature. */
  signature: string
  nonce: string
}

interface Prepared {
  input: WalletSignInInput
  /** Unix seconds, as the API answered it. */
  expiresAt: number
}

/**
 * Fields are handed to a wallet only while they have this long left, so the
 * wallet's approval screen cannot outlast them.
 */
const MIN_LIFE_LEFT_S = 90

/** How long before that point the next set is fetched. */
const REFRESH_AHEAD_S = 15

/**
 * How a wallet proves it is yours: Sign In With Solana, the only proof the
 * API accepts.
 *
 * A plain message signature cannot be tied to a site, so a lookalike page
 * could relay Payvand's text and sign in with the answer. A sign-in names its
 * domain, and the wallet compares it with the page asking.
 *
 * It also fits a phone. Android's Mobile Wallet Adapter opens the wallet app
 * for every request, and Chrome lets a page open an app only during a tap; a
 * sign-in connects and signs in that one visit. The fields come from the API
 * before the tap (`prepare`) and are kept fresh, so the tap goes straight to
 * the wallet instead of waiting on the network: a browser stops treating the
 * request as part of the tap after a few seconds.
 */
export function useWalletSignIn() {
  const { walletSignInInput } = useWalletAuth()
  const { wallet } = useSolanaWallet()
  const signingIn = ref(false)

  /**
   * Behind `NUXT_PUBLIC_RELAYED_WALLET_SIGNING` (plan 0022): a deep-link wallet has no
   * `signIn`, so it signs the same sign-in text through the link client.
   */
  const linkOn = relayedWalletSigningOn()
  const link = linkOn ? useLinkWallet() : null
  const selectedWallet = linkOn ? useSolanaWallets().selectedWallet : ref(null)
  const linkWallet = computed(() => linkWalletFor(selectedWallet.value))

  /** Whether the selected wallet can sign in at all; without it, it cannot link. */
  const canSignIn = computed(() => Boolean(wallet.value?.signIn) || Boolean(linkWallet.value))

  const prepared = new Map<WalletPurpose, Prepared>()
  /** The purposes this page keeps ready, until `release`. */
  const kept = new Set<WalletPurpose>()
  const timers = new Map<WalletPurpose, ReturnType<typeof setTimeout>>()

  /**
   * Set once the wallet's `signIn` fails for any reason but the person
   * cancelling. Connecting and signing in one visit would then fail the same
   * way on every pick, so `connectInput` stops offering it for this page.
   */
  let unusable = false

  function fresh(entry: Prepared | undefined): entry is Prepared {
    return !!entry && entry.expiresAt - Date.now() / 1000 > MIN_LIFE_LEFT_S
  }

  function stopTimer(purpose: WalletPurpose) {
    clearTimeout(timers.get(purpose))
    timers.delete(purpose)
  }

  async function fetchInput(purpose: WalletPurpose): Promise<Prepared> {
    const issued = await walletSignInInput(purpose)
    return { input: issued.input, expiresAt: issued.expires_at }
  }

  /**
   * Keeps fields for `purpose` ready until `release`: fetched now, and again
   * shortly before they get too old to hand out. A failure is left for the tap,
   * which fetches for itself.
   */
  async function prepare(purpose: WalletPurpose): Promise<void> {
    kept.add(purpose)
    stopTimer(purpose)
    let entry: Prepared
    try {
      entry = await fetchInput(purpose)
    } catch {
      prepared.delete(purpose)
      return
    }
    // Released while the request was out: nothing to keep.
    if (!kept.has(purpose)) return
    prepared.set(purpose, entry)
    const dueMs = (entry.expiresAt - MIN_LIFE_LEFT_S - REFRESH_AHEAD_S) * 1000 - Date.now()
    timers.set(purpose, setTimeout(() => void prepare(purpose), Math.max(dueMs, 0)))
  }

  /** Stops keeping fields for `purpose`: the page no longer needs them. */
  function release(purpose: WalletPurpose) {
    kept.delete(purpose)
    prepared.delete(purpose)
    stopTimer(purpose)
  }

  // A background tab holds its timers back, so a person coming back to the
  // page may find the fields stale. Top them up the moment it is visible.
  function onVisible() {
    if (document.visibilityState !== 'visible') return
    for (const purpose of kept) {
      if (!fresh(prepared.get(purpose))) void prepare(purpose)
    }
  }
  if (typeof document !== 'undefined') document.addEventListener('visibilitychange', onVisible)
  if (getCurrentScope()) {
    onScopeDispose(() => {
      if (typeof document !== 'undefined') document.removeEventListener('visibilitychange', onVisible)
      for (const purpose of [...kept]) release(purpose)
    })
  }

  /** Fields to sign, used once: the prepared ones while fresh, else a fetch. */
  async function take(purpose: WalletPurpose): Promise<WalletSignInInput> {
    const ready = prepared.get(purpose)
    prepared.delete(purpose)
    // Whatever happens with these, the next tap should find a set waiting.
    if (kept.has(purpose)) void prepare(purpose)
    if (fresh(ready)) return ready.input
    return (await fetchInput(purpose)).input
  }

  /**
   * Fields for connecting and signing in one visit, or null when that is not
   * on offer: the API would not issue any (a host it does not know), or this
   * wallet's sign-in already failed here. The caller then connects plainly.
   */
  async function connectInput(purpose: WalletPurpose): Promise<WalletSignInInput | null> {
    if (unusable) return null
    try {
      return await take(purpose)
    } catch {
      return null
    }
  }

  /**
   * Opens the wallet once: it connects if it has not, and signs `input`.
   *
   * This calls the wallet's own `signIn`, not `useSolanaSignIn`: that one
   * refuses a wallet that is not connected yet, which is the very case a
   * one-visit pick is for. The wallet's `signIn` connects as part of the
   * sign-in (Mobile Wallet Adapter's `authorize` carries the sign-in payload)
   * and checks the signature it returns.
   */
  async function sign(input: WalletSignInInput): Promise<WalletSignInProof> {
    if (link && linkWallet.value && selectedWallet.value) return await signByLink(input)
    const adapter = wallet.value
    if (!adapter?.signIn) {
      // Nothing was asked of the wallet, so this says nothing about it.
      throw createSolanaError('WALLET_FEATURE_UNSUPPORTED', 'This wallet cannot sign in.')
    }
    signingIn.value = true
    let result: Awaited<ReturnType<NonNullable<typeof adapter.signIn>>>
    try {
      result = await adapter.signIn(input)
    } catch (cause) {
      const error = normalizeSolanaError(cause, 'WALLET_FAILURE')
      if (error.code !== 'USER_REJECTED') unusable = true
      throw error
    } finally {
      signingIn.value = false
      // The wallet may have connected along the way: let the page see it.
      triggerRef(wallet)
    }
    return {
      address: result.account.address,
      signature: encodeBase58(result.signature),
      nonce: input.nonce
    }
  }

  /**
   * The link road: the wallet signs the text the API checks, as plain text.
   * The API verifies it exactly as it verifies a wallet's own sign-in.
   */
  async function signByLink(input: WalletSignInInput): Promise<WalletSignInProof> {
    signingIn.value = true
    try {
      const signed = await link!.signIn(selectedWallet.value!, input)
      return { ...signed, nonce: input.nonce }
    } catch (cause) {
      throw normalizeSolanaError(cause, 'WALLET_FAILURE')
    } finally {
      signingIn.value = false
      triggerRef(wallet)
    }
  }

  /**
   * Proves the selected wallet for `purpose`. A failure, the API's or the
   * wallet's, is thrown for the caller to show.
   */
  async function prove(purpose: WalletPurpose): Promise<WalletSignInProof> {
    return await sign(await take(purpose))
  }

  return { canSignIn, prepare, release, connectInput, sign, prove, signingIn }
}
