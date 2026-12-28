/**
 * The session both auth composables share: the account and its bearer token,
 * in Nuxt state and mirrored to `localStorage`.
 *
 * This file sits in a folder Nuxt does not auto-import, so only `useAuth` and
 * `useWalletAuth` reach the setters; a page reads the session through them.
 */

import { clearAccountCache } from '~/utils/accountCache'
import { clearShopCache } from '~/utils/shopCache'

export interface AuthUser {
  id: string
  email: string
  username: string | null
  wallet: string | null
  created_at: number
}

/** What every route that opens a session answers. */
export interface AuthResponse {
  user: AuthUser
  token: string
}

const TOKEN_KEY = 'payvand.token'
const USER_KEY = 'payvand.user'

const accountListeners = new Set<() => void>()

/**
 * Runs `listener` whenever the signed-in account changes or signs out. For
 * state kept in a module, which outlives the pages that filled it and would
 * otherwise be shown to the next account.
 */
export function onAccountChange(listener: () => void): void {
  accountListeners.add(listener)
}

function accountChanged(): void {
  clearAccountCache()
  clearShopCache()
  for (const listener of accountListeners) listener()
}

export function useAuthState() {
  const user = useState<AuthUser | null>('auth:user', () => null)
  const token = useState<string | null>('auth:token', () => null)

  /** A new session: the account and its token. */
  function persist(next: AuthResponse) {
    if (user.value?.id !== next.user.id) accountChanged()
    token.value = next.token
    user.value = next.user
    if (import.meta.client) {
      localStorage.setItem(TOKEN_KEY, next.token)
      localStorage.setItem(USER_KEY, JSON.stringify(next.user))
    }
  }

  /** The same session, with the account as the API now answers it. */
  function setUser(next: AuthUser) {
    user.value = next
    if (import.meta.client) {
      localStorage.setItem(USER_KEY, JSON.stringify(next))
    }
  }

  function clear() {
    accountChanged()
    token.value = null
    user.value = null
    if (import.meta.client) {
      localStorage.removeItem(TOKEN_KEY)
      localStorage.removeItem(USER_KEY)
    }
  }

  /** Reads the stored session without contacting the server. */
  function restore() {
    if (!import.meta.client || token.value) return
    const stored = localStorage.getItem(TOKEN_KEY)
    if (!stored) return
    token.value = stored
    const cached = localStorage.getItem(USER_KEY)
    if (cached) {
      try {
        user.value = JSON.parse(cached) as AuthUser
      } catch {
        user.value = null
      }
    }
  }

  return { user, token, persist, setUser, clear, restore }
}
