import { httpStatus } from '~/utils/httpStatus'

/**
 * The last answer of a slow read, kept in memory so a page the person comes
 * back to can draw it at once while a fresh read runs behind it. Shops have
 * their own (`shopCache.ts`), because their writes answer with the new value.
 *
 * Same life as that one: one tab, one account. `useAuthState` clears it when
 * the account changes, and it is never filled on the server, where a module is
 * shared by every visitor.
 */
const values = new Map<string, unknown>()
const versions = new Map<string, number>()
let session = 0

function bump(key: string): void {
  versions.set(key, (versions.get(key) ?? 0) + 1)
}

/** Changes when a key is dropped or patched, so an older read can be told. */
export function accountCacheStamp(key: string): string {
  return `${session}:${versions.get(key) ?? 0}`
}

export function peekAccountCache<T>(key: string): T | undefined {
  return values.get(key) as T | undefined
}

/** Always asks; keeps the answer unless a write overtook it. */
export async function readThroughAccountCache<T>(key: string, fetcher: () => Promise<T>): Promise<T> {
  if (import.meta.server) return await fetcher()
  // Registered before the read, so a write by prefix finds it on its way.
  if (!versions.has(key)) versions.set(key, 0)
  const stamp = accountCacheStamp(key)
  try {
    const value = await fetcher()
    if (accountCacheStamp(key) === stamp) values.set(key, value)
    return value
  } catch (error) {
    // A refusal makes the kept copy wrong; a dropped connection does not.
    const status = httpStatus(error)
    if (status && status >= 400 && status < 500 && accountCacheStamp(key) === stamp) values.delete(key)
    throw error
  }
}

/** Forgets every key that starts with `prefix`, after a write changed them. */
export function dropAccountCache(prefix: string): void {
  for (const key of versions.keys()) {
    if (!key.startsWith(prefix)) continue
    bump(key)
    values.delete(key)
  }
}

/** Applies a write to every kept value whose key starts with `prefix`. */
export function patchAccountCache<T>(prefix: string, change: (value: T) => T): void {
  for (const key of versions.keys()) {
    if (!key.startsWith(prefix)) continue
    bump(key)
    if (values.has(key)) values.set(key, change(values.get(key) as T))
  }
}

export function clearAccountCache(): void {
  session += 1
  values.clear()
  versions.clear()
}
