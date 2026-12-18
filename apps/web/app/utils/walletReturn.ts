/**
 * Splits what a wallet opened `/wallet/return` with into the session it answers
 * (`s`), the key that proves this page may answer it (`k`), and the wallet's own
 * answer. The answer is posted without `s` and `k`: the server keeps the key
 * only as a digest, and a copy inside the stored answer would undo that.
 */
export function splitWalletReturn(search: string): {
  sessionId: string
  answerKey: string
  answer: string
} | null {
  const params = new URLSearchParams(search)
  const sessionId = params.get('s')
  const answerKey = params.get('k')
  if (!sessionId || !answerKey) return null
  params.delete('s')
  params.delete('k')
  const rest = params.toString()
  return { sessionId, answerKey, answer: rest ? `?${rest}` : '' }
}
