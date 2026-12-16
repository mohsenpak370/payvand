/**
 * The name the Solana Mobile Wallet Adapter registers under in an Android
 * browser (`SolanaMobileWalletAdapterWalletName` in
 * `@solana-mobile/wallet-standard-mobile`). It is repeated here because the
 * package is only a dependency of a dependency.
 */
export const MOBILE_WALLET_ADAPTER_NAME = 'Mobile Wallet Adapter'

/**
 * Whether each request to this wallet has to start from a tap.
 *
 * The Mobile Wallet Adapter opens the wallet app again for every request,
 * including a message signature right after a connect. Chrome on Android opens
 * an app from a page only during a user gesture. Without one, the navigation is
 * dropped without an error, the adapter sees no blur within three seconds, and
 * it reports "Found no installed wallet that supports the mobile wallet
 * protocol". So a signature for this wallet has to come from its own tap, not
 * from a watcher after the connect.
 */
export function walletNeedsTapPerRequest(walletName: string | null | undefined): boolean {
  return walletName === MOBILE_WALLET_ADAPTER_NAME
}

/**
 * Whether a picked wallet should connect through Sign In With Solana, so the
 * connect and the proof share one wallet visit. Only the wallets that need a
 * tap per request do: an extension's connect and signature both work from one
 * tap already, and its plain connect is the better-tested path.
 */
export function walletSignsInOnConnect(
  wallet: { name?: string, capabilities?: { signIn?: boolean } } | null | undefined
): boolean {
  return walletNeedsTapPerRequest(wallet?.name) && !!wallet?.capabilities?.signIn
}
