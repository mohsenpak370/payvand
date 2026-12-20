/**
 * A small JSON value kept in the browser's localStorage, for view choices that
 * should survive a reload and a trip to another page. Every read and write is
 * guarded: private mode or a full store leaves the page working with defaults.
 */

export function readStoredObject(key: string): Record<string, unknown> | null {
  try {
    if (typeof localStorage === 'undefined') return null
    const parsed: unknown = JSON.parse(localStorage.getItem(key) ?? 'null')
    return typeof parsed === 'object' && parsed !== null && !Array.isArray(parsed)
      ? parsed as Record<string, unknown>
      : null
  } catch {
    return null
  }
}

/** Write the value, or remove the key when `value` is null. */
export function writeStoredObject(key: string, value: Record<string, unknown> | null): void {
  try {
    if (typeof localStorage === 'undefined') return
    if (value === null) localStorage.removeItem(key)
    else localStorage.setItem(key, JSON.stringify(value))
  } catch {
    // Private mode without storage: the choice still holds for this visit.
  }
}
