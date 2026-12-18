import { transact } from '@solana-mobile/mobile-wallet-adapter-protocol'
import { address, getBase64Decoder, getBase64Encoder } from '@vue-solana/nuxt/kit'
import type { PayingWallet } from './useCheckoutPayment'
import type { WalletSignInInput } from './useWalletAuth'
import type { WalletSignInProof } from './useWalletSignIn'
import type { WireBytes } from './usePaymentProgram'

/**
 * The Mobile Wallet Adapter chain for a cluster name as invoices carry it.
 */
export function mobileWalletChain(cluster: string): `solana:${string}` {
  if (cluster === 'mainnet-beta' || cluster === 'mainnet') return 'solana:mainnet'
  return `solana:${cluster}`
}

/**
 * How this site introduces itself to the wallet. The same identity
 * `@vue-solana`'s own Mobile Wallet Adapter registration derives, so a wallet
 * that already trusts this site sees the same name and icon.
 */
function appIdentity(): { name: string, uri: string, icon?: string } {
  const meta = (selector: string) =>
    document.querySelector<HTMLMetaElement>(selector)?.content.trim() || undefined
  const name = meta('meta[name="application-name"]')
    ?? meta('meta[property="og:site_name"]')
    ?? window.location.hostname
  const link = document.querySelector<HTMLLinkElement>(
    'link[rel="icon"], link[rel="shortcut icon"], link[rel="apple-touch-icon"]'
  )
  const origin = window.location.origin
  const icon = link?.href?.startsWith(`${origin}/`) ? link.href.slice(origin.length + 1) : undefined
  return { name: name || 'Payvand', uri: origin, ...(icon ? { icon } : {}) }
}

function base58FromBase64(value: string): string {
  return encodeBase58(Uint8Array.from(getBase64Encoder().encode(value)))
}

/**
 * Android's one-visit checkout: one Mobile Wallet Adapter session that
 * connects, signs the buyer in when the wallet is linked to an account, and
 * signs the payment, so the wallet app opens exactly once.
 *
 * Chrome opens another app from a page only during a tap, and the adapter
 * opens the wallet once per session. So everything is asked inside one
 * session:
 *
 * 1. `authorize` with Sign In With Solana fields the API issued beforehand —
 *    one approval that connects and signs Payvand's domain-bound message.
 * 2. While the wallet waits, the page hands that proof to
 *    `/api/auth/wallet/signin`. A wallet linked to an account opens a session;
 *    one that is not linked simply pays signed out.
 * 3. Still in the session, `pay` prepares the relayer's settle, checks it, and
 *    asks the same wallet to sign it — the second approval, same visit.
 *
 * `transact` has to be the first thing the tap does: anything awaited before it
 * can push the wallet's launch outside the tap, and Chrome then drops it
 * without an error. That is why the sign-in fields come in already fetched.
 */
export async function payInOneMobileVisit(options: {
  cluster: string
  /** Sign-in fields to connect with, or null to connect without signing in. */
  signInInput: WalletSignInInput | null
  /** Hands a sign-in proof to the API. Its failure never stops the payment. */
  signIn: (proof: WalletSignInProof) => Promise<void>
  /** Pays with the session's wallet. */
  pay: (wallet: PayingWallet) => Promise<void>
}): Promise<void> {
  const identity = appIdentity()
  const chain = mobileWalletChain(options.cluster)
  await transact(async (wallet) => {
    const authorization = await wallet.authorize({
      chain,
      identity,
      ...(options.signInInput
        ? { sign_in_payload: { ...options.signInInput, domain: options.signInInput.domain || window.location.host } }
        : {})
    })
    const account = authorization.accounts[0]
    if (!account) throw new Error('The wallet authorized no account.')
    const buyer = base58FromBase64(account.address)

    const signedIn = authorization.sign_in_result
    if (options.signInInput && signedIn) {
      try {
        await options.signIn({
          address: base58FromBase64(signedIn.address),
          signature: base58FromBase64(signedIn.signature),
          nonce: options.signInInput.nonce
        })
      } catch {
        // Not linked to an account, or the API refused: the buyer pays signed
        // out, exactly as they would have without the sign-in.
      }
    }

    await options.pay({
      address: address(buyer),
      async signTransactions(wires: WireBytes[]) {
        const { signed_payloads } = await wallet.signTransactions({
          payloads: wires.map(wire => getBase64Decoder().decode(new Uint8Array(wire)))
        })
        return signed_payloads.map(payload => Uint8Array.from(getBase64Encoder().encode(payload)))
      }
    })
  })
}
