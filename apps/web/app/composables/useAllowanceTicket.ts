import type { SupportedCurrency } from './usePaymentApi'

/**
 * The app key as both screens show it, so the person can see the request in
 * the wallet is the one their own app made. Six characters at each end: a key
 * ground to match four would be within an attacker's reach, twelve is not.
 */
export function allowanceKeyLabel(key: string): string {
  return key.length > 14 ? `${key.slice(0, 6)}…${key.slice(-6)}` : key
}

/** The three things the budget page can ask a wallet to approve. */
export type AllowanceIntent = 'save' | 'refill' | 'rotate'

/** What the wallet's browser is asked to approve, and who must sign it. */
export interface AllowanceTicket {
  session_key: string
  currency: SupportedCurrency
  /** The monthly limit in display units, as the person typed it. */
  limit: number
  intent: AllowanceIntent
  /** The account's linked wallet: the only one that may sign. */
  wallet: string
  expires_at: number
}

/**
 * Plan 0030: the installed iPhone app's allowance, approved in the wallet's own
 * browser. The app issues a ticket naming its session key; `/approve` reads it
 * with no session, signs with the linked wallet, and closes it.
 */
export function useAllowanceTicket() {
  const base = useRuntimeConfig().public.apiBase

  async function issue(request: {
    session_key: string
    currency: SupportedCurrency
    limit: number
    intent: AllowanceIntent
  }): Promise<{ ticket: string, expires_at: number }> {
    return await $fetch(`${base}/api/wallet/allowance-tickets`, {
      method: 'POST',
      headers: authHeaders(),
      body: request
    })
  }

  async function read(ticket: string): Promise<AllowanceTicket> {
    return await $fetch(`${base}/api/wallet/allowance-tickets/${encodeURIComponent(ticket)}`)
  }

  async function close(ticket: string): Promise<void> {
    await $fetch(`${base}/api/wallet/allowance-tickets/${encodeURIComponent(ticket)}/done`, {
      method: 'POST'
    })
  }

  return { issue, read, close }
}
