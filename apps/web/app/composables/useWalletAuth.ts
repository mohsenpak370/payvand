import { type AuthResponse, type AuthUser, useAuthState } from './auth/session'

export type WalletPurpose = 'link' | 'signin'

/**
 * The fields of a Sign In With Solana request, as the API issued them. The app
 * passes them to the wallet unchanged: the API rebuilds the same text to check
 * the signature, so any change here fails the link.
 */
export interface WalletSignInInput {
  domain: string
  statement: string
  uri: string
  version: string
  nonce: string
}

export interface WalletSignInIssued {
  purpose: WalletPurpose
  /** Unix seconds. */
  expires_at: number
  input: WalletSignInInput
}

/**
 * The wallet routes of an account: proving a wallet is yours, attaching it,
 * detaching it, and opening a session with it.
 *
 * A wallet proves itself with Sign In With Solana: it signs the standard
 * message built from fields the API issued (`walletSignInInput`), and the
 * call that follows names their `nonce`. `useWalletSignIn` drives the wallet.
 */
export function useWalletAuth() {
  const base = useRuntimeConfig().public.apiBase
  const { persist, setUser } = useAuthState()

  /**
   * The fields of a Sign In With Solana request, issued before the wallet names
   * its address, so one wallet visit can connect and sign. The API accepts
   * only its own hosts as the domain. Single use, five minutes.
   */
  async function walletSignInInput(purpose: WalletPurpose): Promise<WalletSignInIssued> {
    return await $fetch<WalletSignInIssued>(`${base}/api/auth/wallet/sign-in-input`, {
      method: 'POST',
      body: { purpose, domain: window.location.host }
    })
  }

  /** Attaches the signed-in wallet to the account that is signed in now. */
  async function linkWallet(address: string, signature: string, nonce: string): Promise<AuthUser> {
    const response = await $fetch<{ user: AuthUser }>(`${base}/api/auth/wallet/link`, {
      method: 'POST',
      headers: authHeaders(),
      body: { address, signature, nonce }
    })
    setUser(response.user)
    return response.user
  }

  /**
   * A one-time ticket for the wallet's own browser.
   *
   * That browser opens with no session of this app, so it cannot call `link` as
   * this account. The ticket says which account to attach the wallet to; the
   * wallet's signature still has to match, so the ticket alone links nothing.
   */
  async function walletLinkTicket(): Promise<{ ticket: string, expires_at: number }> {
    return await $fetch<{ ticket: string, expires_at: number }>(
      `${base}/api/auth/wallet/link-ticket`,
      { method: 'POST', headers: authHeaders() }
    )
  }

  /** Finishes that link from the wallet's browser: the ticket and a sign-in. */
  async function linkWalletWithTicket(
    ticket: string,
    address: string,
    signature: string,
    nonce: string
  ): Promise<void> {
    await $fetch(`${base}/api/auth/wallet/link-ticket/complete`, {
      method: 'POST',
      body: { ticket, address, signature, nonce }
    })
  }

  /** Detaches the wallet; email and password keep working. */
  async function unlinkWallet(): Promise<AuthUser> {
    const response = await $fetch<{ user: AuthUser }>(`${base}/api/auth/wallet/unlink`, {
      method: 'POST',
      headers: authHeaders()
    })
    setUser(response.user)
    return response.user
  }

  /** Opens a session for the account the wallet is linked to. */
  async function signinWithWallet(address: string, signature: string, nonce: string): Promise<AuthUser> {
    const response = await $fetch<AuthResponse>(`${base}/api/auth/wallet/signin`, {
      method: 'POST',
      body: { address, signature, nonce }
    })
    persist(response)
    return response.user
  }

  return {
    walletSignInInput,
    linkWallet,
    walletLinkTicket,
    linkWalletWithTicket,
    unlinkWallet,
    signinWithWallet
  }
}
