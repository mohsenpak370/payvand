import { triggerRef } from 'vue'
import type { Signature } from '@vue-solana/nuxt/kit'
import { confirmTransactionSignature, createSolanaError } from '@vue-solana/nuxt/core'
import { decodeBase58, encodeBase58 } from '~/utils/base58'
import { type LinkAnswer, type LinkMethod, type LinkWallet, linkWalletById, walletSession } from '~/utils/walletLink'
import { mirrorLinkSession } from '~/utils/walletLinkMirror'
import type { WalletSignInInput } from './useWalletAuth'

/**
 * Whether deep-link wallets take the relayed road of plan 0022. Off unless
 * `NUXT_PUBLIC_RELAYED_WALLET_SIGNING` is `on`; a page or test without the runtime config
 * reads it as off, so nothing changes until the flag is set.
 */
export function relayedWalletSigningOn(): boolean {
  try {
    const value = useRuntimeConfig().public.relayedWalletSigning as unknown
    return value === 'on' || value === true || value === 'true' || value === '1'
  } catch {
    return false
  }
}

/** The wallet as vue-solana lists it: only its name and source matter here. */
interface ListedWallet {
  name: string
  source?: string
}

/**
 * The link wallet for a listed one, or null when it takes the library's road:
 * the flag is off, it is an extension or in-wallet browser, or the link client
 * does not know it.
 */
export function linkWalletFor(wallet: ListedWallet | null | undefined): LinkWallet | null {
  if (!wallet || wallet.source !== 'deep-link' || !relayedWalletSigningOn()) return null
  return linkWalletById(wallet.name.toLowerCase())
}

/**
 * The exact text the API checks a sign-in against (`message_text` in the API's
 * `wallet/sign_in.rs`), the same text a wallet’s own `signIn`
 * builds from the fields.
 */
export function signInMessageText(input: WalletSignInInput, address: string): string {
  return `${input.domain} wants you to sign in with your Solana account:\n`
    + `${address}\n\n${input.statement}\n\n`
    + `URI: ${input.uri}\nVersion: ${input.version}\nNonce: ${input.nonce}`
}

/** A wallet refusal reads as the library's, so every caller's handling holds. */
function asSolanaError(error: unknown) {
  const message = error instanceof Error ? error.message : String(error)
  const refused = message === 'cancelled' || message.startsWith('The wallet refused')
  return createSolanaError(refused ? 'USER_REJECTED' : 'WALLET_FAILURE', message, { cause: error })
}

/**
 * The four wallet actions over the link client: each opens the wallet once and
 * resolves when its answer, relayed through the API, reaches this app — which
 * may be the installed iPhone app the wallet could not return to.
 */
export function useLinkWallet() {
  const link = useWalletLink()
  const { selectWallet } = useSolanaWallets()
  const { wallet: adapter } = useSolanaWallet()

  async function ask(wallet: LinkWallet, method: LinkMethod, input?: { transaction?: string, message?: string }): Promise<LinkAnswer> {
    try {
      return await link.request(wallet, method, input)
    } catch (error) {
      throw asSolanaError(error)
    }
  }

  /** The link wallet of the selected wallet, which must have connected here. */
  function connectedLink(wallet: ListedWallet | null | undefined): LinkWallet {
    const linked = linkWalletFor(wallet)
    if (!linked || !walletSession(linked.id)) {
      throw createSolanaError('WALLET_NOT_CONNECTED', 'Connect this wallet again before signing.')
    }
    return linked
  }

  /**
   * Connects `wallet` and hands the session to vue-solana, so the rest of the
   * app sees it connected the usual way. Resolves the address.
   */
  async function connect(wallet: ListedWallet): Promise<string> {
    const linked = linkWalletFor(wallet)
    if (!linked) throw createSolanaError('WALLET_FEATURE_UNSUPPORTED', 'This wallet does not connect by link.')
    const answer = await ask(linked, 'connect')
    if (answer.kind !== 'connect') throw createSolanaError('WALLET_FAILURE', 'The wallet answered something else.')
    const session = walletSession(linked.id)
    if (session) mirrorLinkSession(session)
    selectWallet(wallet as Parameters<typeof selectWallet>[0])
    triggerRef(adapter)
    return answer.address
  }

  /**
   * Signs the sign-in text for `input`, connecting first when the wallet has
   * no session here (two wallet visits then). The wallet signs plain text: it
   * does not compare the domain with the page as a wallet's own `signIn` does.
   */
  async function signIn(wallet: ListedWallet, input: WalletSignInInput): Promise<{ address: string, signature: string }> {
    const linked = linkWalletFor(wallet)
    if (!linked) throw createSolanaError('WALLET_FEATURE_UNSUPPORTED', 'This wallet does not sign by link.')
    if (!walletSession(linked.id)) await connect(wallet)
    const address = walletSession(linked.id)?.address
    if (!address) throw createSolanaError('WALLET_NOT_CONNECTED', 'The wallet did not connect.')
    const message = encodeBase58(new TextEncoder().encode(signInMessageText(input, address)))
    const answer = await ask(linked, 'signMessage', { message })
    if (answer.kind !== 'signedMessage') throw createSolanaError('WALLET_FAILURE', 'The wallet answered something else.')
    return { address, signature: answer.signature }
  }

  /** Signs wire transactions one wallet visit each, as the deep links take one. */
  async function signTransactions(wallet: ListedWallet | null | undefined, transactions: Uint8Array[]): Promise<Uint8Array[]> {
    const linked = connectedLink(wallet)
    const signed: Uint8Array[] = []
    for (const transaction of transactions) {
      const answer = await ask(linked, 'signTransaction', { transaction: encodeBase58(new Uint8Array(transaction)) })
      if (answer.kind !== 'signed') throw createSolanaError('WALLET_FAILURE', 'The wallet answered something else.')
      signed.push(decodeBase58(answer.transaction))
    }
    return signed
  }

  /** The wallet signs and sends; the signature, confirmed when asked. */
  async function signAndSend(
    wallet: ListedWallet | null | undefined,
    transaction: Uint8Array,
    confirm: { client: Parameters<typeof confirmTransactionSignature>[0], options?: Parameters<typeof confirmTransactionSignature>[2] } | null
  ): Promise<Signature> {
    const linked = connectedLink(wallet)
    const answer = await ask(linked, 'signAndSendTransaction', { transaction: encodeBase58(new Uint8Array(transaction)) })
    if (answer.kind !== 'sent') throw createSolanaError('WALLET_FAILURE', 'The wallet answered something else.')
    const signature = answer.signature as Signature
    if (confirm) await confirmTransactionSignature(confirm.client, signature, confirm.options)
    return signature
  }

  return { waiting: link.waiting, cancel: link.cancel, connect, signIn, signTransactions, signAndSend }
}
