import { linkWalletFor, useLinkWallet, relayedWalletSigningOn } from './useLinkWallet'

/**
 * The two transaction signs every wallet step uses, with the library's own
 * shape, so the call sites change nothing but the name. A deep-link wallet goes
 * through the link client when `NUXT_PUBLIC_RELAYED_WALLET_SIGNING` is on (plan 0022), and
 * every other wallet — and every wallet while the flag is off — through
 * vue-solana as before.
 */
export function useWalletSignTransactions() {
  const library = useSolanaSignTransactions()
  if (!relayedWalletSigningOn()) return { execute: library.execute }

  const link = useLinkWallet()
  const { selectedWallet } = useSolanaWallets()

  const execute: typeof library.execute = async (transactions) => {
    if (!linkWalletFor(selectedWallet.value)) return await library.execute(transactions)
    const signed = await link.signTransactions(
      selectedWallet.value,
      transactions as unknown as Uint8Array[]
    )
    return signed as unknown as Awaited<ReturnType<typeof library.execute>>
  }
  return { execute }
}

export function useWalletSignAndSendTransaction() {
  const library = useSolanaSignAndSendTransaction()
  if (!relayedWalletSigningOn()) return { execute: library.execute }

  const link = useLinkWallet()
  const { selectedWallet } = useSolanaWallets()
  const { client } = useSolanaClient()

  const execute: typeof library.execute = async (transaction, options) => {
    if (!linkWalletFor(selectedWallet.value)) return await library.execute(transaction, options)
    // The wallet sends, so the send options are the wallet's to choose; only
    // the wait for confirmation is the caller's.
    return await link.signAndSend(
      selectedWallet.value,
      transaction as unknown as Uint8Array,
      options?.confirm ? { client, options: options.confirmation } : null
    )
  }
  return { execute }
}
