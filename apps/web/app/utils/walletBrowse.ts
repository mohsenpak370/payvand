/**
 * Links that open a page inside a wallet app's own browser.
 *
 * Inside that browser the wallet is injected like an extension, so connecting
 * and approving the payment are sheets in the same app: no switching back and
 * forth between the browser and the wallet. On iPhone, where there is no Mobile
 * Wallet Adapter, this is the only way to pay without two app switches.
 *
 * The formats are the wallets' documented universal links:
 * - Phantom: https://phantom.app/ul/browse/<url>?ref=<origin>
 * - Solflare: https://solflare.com/ul/v1/browse/<url>?ref=<origin>
 */
export interface WalletBrowseLink {
  wallet: string
  href: string
}

const BROWSERS: { wallet: string, base: string }[] = [
  { wallet: 'Phantom', base: 'https://phantom.app/ul/browse/' },
  { wallet: 'Solflare', base: 'https://solflare.com/ul/v1/browse/' }
]

export function walletBrowseLinks(pageUrl: string): WalletBrowseLink[] {
  const ref = encodeURIComponent(new URL(pageUrl).origin)
  return BROWSERS.map(({ wallet, base }) => ({
    wallet,
    href: `${base}${encodeURIComponent(pageUrl)}?ref=${ref}`
  }))
}

/** A phone, where a wallet is an app rather than a browser extension. */
export function isHandheld(userAgent: string): boolean {
  return /Android|iPhone|iPad|iPod/i.test(userAgent)
}
