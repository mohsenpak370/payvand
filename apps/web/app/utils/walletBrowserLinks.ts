/**
 * The deep link that opens a page inside a wallet app's own browser.
 *
 * An iPhone browser cannot inject a wallet, so a page outside the wallet can
 * only connect by handing the request to the wallet app and hoping the answer
 * comes back to the same browser. Opened inside the wallet's own browser, the
 * page gets a real provider and connects the ordinary way.
 *
 * Only the three wallets that document a browse link are listed, matched by the
 * name the wallet library gives them. Anything else gets null and keeps its
 * plain connect button.
 */
const BROWSE_LINKS: Record<string, (url: string, ref: string) => string> = {
  phantom: (url, ref) => `https://phantom.com/ul/browse/${url}?ref=${ref}`,
  solflare: (url, ref) => `https://solflare.com/ul/v1/browse/${url}?ref=${ref}`,
  backpack: (url, ref) => `https://backpack.app/ul/v1/browse/${url}?ref=${ref}`
}

/**
 * The link that opens `pageUrl` in this wallet's browser, or null when the
 * wallet has no such link. Both parts are encoded: an unencoded `?` or `&` in
 * the page's own URL would otherwise cut the link short.
 */
export function walletBrowserLink(
  wallet: { name?: string },
  pageUrl: string,
  ref: string
): string | null {
  const build = BROWSE_LINKS[(wallet.name ?? '').toLowerCase()]
  if (!build) return null
  return build(encodeURIComponent(pageUrl), encodeURIComponent(ref))
}
