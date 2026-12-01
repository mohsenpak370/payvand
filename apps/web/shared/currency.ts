/**
 * The currencies a payment can be priced in.
 *
 * It lives in `shared/` because both sides of the app name it: the pages that
 * pick a currency, and the server routes that read a shop's menu — which is
 * priced in it. A copy in `app/` would have to be imported by the server, and
 * that import drags the whole client composable it came from into the server's
 * type check.
 */
export type SupportedCurrency = 'sol' | 'usdc' | 'eurc'
