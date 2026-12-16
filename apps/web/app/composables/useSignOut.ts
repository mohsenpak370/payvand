/**
 * The person's own "Sign out": it ends the account session and this browser's
 * wallet connection with it.
 *
 * Left connected, the wallet outlived the session: the sign-in page showed the
 * previous account's address, and the next person on a shared device would
 * inherit it, at checkout too. Signing in again needs no connected wallet; the
 * wallet button connects and signs in from one tap.
 *
 * This is a plain disconnect, not `useWalletDisconnect`: that one also unlinks
 * the wallet from the account, and a sign-out must leave the link alone. Nothing
 * on chain changes, so an open allowance stays exactly as it was.
 *
 * Only this action disconnects. A session that merely expires leaves the wallet
 * connected, since the person did not ask to leave.
 */
export function useSignOut() {
  const { signout } = useAuth()
  const { disconnect } = useSolanaWallet()
  const { selectWallet } = useSolanaWallets()

  async function signOut(): Promise<void> {
    await signout()
    try {
      await disconnect()
    } catch {
      // A wallet adapter can refuse to close; the session has ended anyway.
    } finally {
      // Drop the saved choice so a reload cannot reconnect it.
      selectWallet(null)
    }
  }

  return { signOut }
}
