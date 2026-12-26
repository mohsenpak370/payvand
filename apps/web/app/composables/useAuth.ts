import { type AuthResponse, type AuthUser, useAuthState } from './auth/session'

export type { AuthUser } from './auth/session'

/**
 * The session probe must never pin the router: the dev proxy holds
 * requests to a stopped API forever instead of failing fast, so a hung
 * probe would leave every protected page blank.
 */
const SESSION_CHECK_TIMEOUT_MS = 5000

/** Shared so concurrent calls to `ensureSession` share one round trip. */
let inflight: Promise<boolean> | null = null

/**
 * Email + password accounts backed by the Axum API, and the session they open.
 *
 * The session is an opaque bearer token in `localStorage`. `users.wallet`
 * holds the Solana address linked from the profile page; the wallet routes,
 * including signing in with that wallet, are in `useWalletAuth`.
 */
export function useAuth() {
  const base = useRuntimeConfig().public.apiBase
  const { user, token, persist, setUser, clear, restore } = useAuthState()

  async function signup(email: string, password: string): Promise<AuthUser> {
    const response = await $fetch<AuthResponse>(`${base}/api/auth/signup`, {
      method: 'POST',
      body: { email, password }
    })
    persist(response)
    return response.user
  }

  async function signin(email: string, password: string): Promise<AuthUser> {
    const response = await $fetch<AuthResponse>(`${base}/api/auth/signin`, {
      method: 'POST',
      body: { email, password }
    })
    persist(response)
    return response.user
  }

  /** Sets the optional username, or removes it when empty. */
  async function updateUsername(username: string): Promise<AuthUser> {
    const updated = await $fetch<AuthUser>(`${base}/api/auth/me`, {
      method: 'PATCH',
      headers: authHeaders(),
      body: { username }
    })
    setUser(updated)
    return updated
  }

  async function signout() {
    try {
      await $fetch(`${base}/api/auth/signout`, {
        method: 'POST',
        headers: authHeaders()
      })
    } catch {
      // The server may already have dropped the session; clear it anyway.
    }
    clear()
  }

  /**
   * Starts password recovery. The API answers the same generic message for
   * every address, so success only means "the request was accepted" — the
   * page must never claim that an email was definitely sent.
   */
  async function forgotPassword(email: string): Promise<string> {
    const response = await $fetch<{ ok: boolean, message: string }>(
      `${base}/api/auth/forgot-password`,
      { method: 'POST', body: { email } }
    )
    return response.message
  }

  async function resetPassword(token: string, password: string): Promise<void> {
    await $fetch(`${base}/api/auth/reset-password`, {
      method: 'POST',
      body: { token, password }
    })
  }

  /**
   * True only when the server explicitly rejected the token. A network
   * failure (API restarting, dev proxy hiccup) says nothing about the
   * session and must never log the visitor out.
   */
  function isAuthRejection(error: unknown): boolean {
    if (typeof error !== 'object' || error === null) return false
    const { status, statusCode } = error as { status?: number, statusCode?: number }
    return status === 401 || statusCode === 401
  }

  /**
   * Restores the stored session and checks it against the server. Resolves
   * `false` when there is no usable account, so route middleware can bounce
   * the visitor to /signin.
   */
  async function ensureSession(): Promise<boolean> {
    if (import.meta.server) return false
    if (user.value && token.value) return true
    if (inflight) return inflight

    inflight = (async () => {
      restore()
      if (!token.value) return false
      try {
        const me = await $fetch<AuthUser>(`${base}/api/auth/me`, {
          headers: authHeaders(),
          signal: AbortSignal.timeout(SESSION_CHECK_TIMEOUT_MS)
        })
        setUser(me)
        return true
      } catch (error) {
        // Only an explicit 401 means the session is dead. Anything else is
        // a transport problem: keep the cached session so a flaky API
        // cannot flash the login page over a still-valid account.
        if (isAuthRejection(error)) {
          clear()
          return false
        }
        return Boolean(user.value || token.value)
      }
    })()

    const result = await inflight
    inflight = null
    return result
  }

  /**
   * Re-reads the signed-in account. A step finished elsewhere — a wallet linked
   * from the wallet's own browser — changes the account without this page
   * knowing, and the installed iPhone app cannot be told: it can only look
   * again when it comes back to the front.
   */
  async function refreshUser(): Promise<void> {
    if (import.meta.server || !token.value) return
    try {
      const me = await $fetch<AuthUser>(`${base}/api/auth/me`, {
        headers: authHeaders(),
        signal: AbortSignal.timeout(SESSION_CHECK_TIMEOUT_MS)
      })
      setUser(me)
    } catch (error) {
      if (isAuthRejection(error)) clear()
    }
  }

  return {
    user,
    token,
    refreshUser,
    signup,
    signin,
    updateUsername,
    signout,
    forgotPassword,
    resetPassword,
    ensureSession,
    restore
  }
}

/**
 * The `Authorization` header for the signed-in account, or none when signed
 * out. Every API-facing composable needs it, and a hand-written copy is a 401
 * waiting to happen, so there is one.
 */
export function authHeaders(): Record<string, string> {
  const { token } = useAuthState()
  return token.value ? { authorization: `Bearer ${token.value}` } : {}
}
