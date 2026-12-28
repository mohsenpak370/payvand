/**
 * What Vercel Web Analytics is told about a page: its address with the parts
 * that belong to someone taken out.
 *
 * A payment link (`/p/<id>?k=…`) opens an invoice, and an older one
 * (`/p/<token>`) carries it whole — the seller's wallet, the amount, the memo
 * and their account id. `?p=` carries the same on `/pay` and `/scan`, and a reset link carries a live token. So the query and fragment
 * never leave, and every id in a path is replaced by the route's own name for
 * it. The dashboard still counts each page; it just cannot read one.
 */
const ID_ROUTES: Array<[RegExp, string]> = [
  [/^\/p\/[^/]+/, '/p/[token]'],
  [/^\/r\/[^/]+/, '/r/[id]'],
  [/^\/s\/[^/]+/, '/s/[id]'],
  [/^\/shops\/[^/]+/, '/shops/[id]']
]

/** The URL to report, or null — which sends nothing — when it cannot be read. */
export function redactAnalyticsUrl(raw: string): string | null {
  let url: URL
  try {
    url = new URL(raw)
  } catch {
    return null
  }
  let path = url.pathname
  for (const [pattern, name] of ID_ROUTES) {
    if (pattern.test(path)) {
      path = path.replace(pattern, name)
      break
    }
  }
  return `${url.origin}${path}`
}
