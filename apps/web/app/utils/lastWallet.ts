/**
 * The wallet this device last picked, by name. An iPhone browser cannot see
 * which wallet apps are installed, so the list is the same fixed set on every
 * phone; the one this person used before is the best guess at the one they
 * have, and goes first. It is a device preference, not an account setting.
 */
export const LAST_WALLET_STORAGE_KEY = 'payvand.last-wallet.v1'

export function readLastWallet(): string | null {
  try {
    return localStorage.getItem(LAST_WALLET_STORAGE_KEY) || null
  } catch {
    // No storage (private mode, embedded webview): nothing remembered.
    return null
  }
}

export function writeLastWallet(name: string): void {
  try {
    localStorage.setItem(LAST_WALLET_STORAGE_KEY, name)
  } catch {
    // No storage: the order simply stays the library's.
  }
}

/** The list with the remembered wallet first and the rest in their own order. */
export function rememberedFirst<T extends { name: string }>(wallets: T[], last: string | null): T[] {
  const index = last ? wallets.findIndex(wallet => wallet.name === last) : -1
  if (index <= 0) return wallets
  return [wallets[index]!, ...wallets.slice(0, index), ...wallets.slice(index + 1)]
}
