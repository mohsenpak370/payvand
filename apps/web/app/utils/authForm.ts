/** Mirrors `MIN_PASSWORD_LEN` in the Axum API. */
export const MIN_PASSWORD_LENGTH = 8

/**
 * Where to go after signing in: only same-origin style paths (`/payment`, not
 * `//evil.com`), so a crafted `?next=` cannot send the visitor off the site.
 */
export function safeNextPath(value: unknown): string {
  if (typeof value !== 'string') return '/'
  if (!value.startsWith('/') || value.startsWith('//')) return '/'
  return value
}
