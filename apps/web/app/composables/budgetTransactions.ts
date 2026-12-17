import type { SolanaClient } from '@vue-solana/nuxt'
import {
  appendTransactionMessageInstruction,
  createTransactionMessage,
  getBase64EncodedWireTransaction,
  getTransactionDecoder,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  signTransactionMessageWithSigners,
  type Address,
  type Instruction,
  type KeyPairSigner
} from '@vue-solana/nuxt/kit'
import { createSolanaError } from '@vue-solana/nuxt/core'
import { base64WireTransaction, describeProgramErrorCode } from './usePaymentProgram'
import { encodeBase58 } from '~/utils/base58'
import type { compileWireTransaction } from './usePaymentProgram'
import { peekSessionSigner } from './useSessionKey'
import { sweepableLamports, transferLamportsInstruction } from './budgetMath'

/**
 * Runs the compiled transaction through the cluster's simulator (no signature
 * needed) and throws a user-facing message when it would fail.
 */
export async function preflightBudgetTransaction(
  client: SolanaClient,
  wire: Awaited<ReturnType<typeof compileWireTransaction>>
): Promise<void> {
  const simulation = await client.rpc
    .simulateTransaction(getBase64EncodedWireTransaction(getTransactionDecoder().decode(wire)), {
      encoding: 'base64',
      commitment: 'confirmed',
      sigVerify: false,
      replaceRecentBlockhash: true
    })
    .send()
  const err = simulation.value.err
  if (err === null) return

  // Kit's RPC hands the custom code back as a bigint — Number() it so the IDL
  // lookup (numeric codes) can match.
  const custom
    = typeof err === 'object'
      && err !== null
      && 'InstructionError' in err
      && Array.isArray(err.InstructionError)
      ? (err.InstructionError[1] as { Custom?: number | bigint } | undefined)?.Custom
      : undefined
  const anchorMessage = custom !== undefined ? describeProgramErrorCode(Number(custom)) : null
  if (anchorMessage) {
    throw new Error(anchorMessage)
  }
  // Anchor's built-in errors (ConstraintSeeds, AccountNotInitialized, …) are
  // not in the IDL table, but their message is in the logs.
  const anchorLog = simulation.value.logs?.find((line: string) => line.includes('Error Message:'))
  const loggedMessage = anchorLog?.match(/Error Message: (.+?)\.?$/)?.[1]
  if (loggedMessage) {
    throw new Error(loggedMessage)
  }
  if (simulation.value.logs?.some((line: string) => line.includes('insufficient lamports'))) {
    throw new Error(appT('errors.solForLimit'))
  }
  throw new Error(appT('errors.rejectedOnChain'))
}

/** How often a sent transaction's status is asked for. */
export const CONFIRM_POLL_MS = 1500

/** How long a sent transaction is waited for before the page gives up. */
export const CONFIRM_TIMEOUT_MS = 120_000

/**
 * How many status reads in a row may fail before the wait gives up. A read that
 * fails (a rate limit, a dropped connection) says nothing about the
 * transaction, which is already on its way: giving up on the first one told the
 * person "not sent" about an allowance that was set.
 */
const MAX_FAILED_READS = 8

/**
 * Sent, but not seen confirmed in time. Coded as a timeout, so a page can say
 * "check your wallet before retrying" rather than "not sent".
 */
function notConfirmed(cause?: unknown) {
  return createSolanaError('TRANSACTION_TIMEOUT', appT('errors.notConfirmed'), { cause })
}

function sleep(ms: number) {
  return new Promise<void>((resolve) => {
    setTimeout(resolve, ms)
  })
}

/**
 * Waits until a sent transaction is confirmed, not just processed. The close
 * page reads the chain right after this: returning on a processed status would
 * let that read see an allowance the next block is about to remove.
 *
 * A failed status read is retried, a little slower each time, instead of
 * failing the wait: only the transaction's own error, a run of failed reads or
 * the timeout ends it.
 */
export async function confirmSignature(
  client: SolanaClient,
  signature: string
): Promise<string> {
  const signatures = [signature] as unknown as Parameters<
    typeof client.rpc.getSignatureStatuses
  >[0]
  const deadline = Date.now() + CONFIRM_TIMEOUT_MS
  let failedReads = 0
  for (;;) {
    let status
    try {
      status = (await client.rpc
        .getSignatureStatuses(signatures, { searchTransactionHistory: true })
        .send()).value[0]
      failedReads = 0
    } catch (error) {
      failedReads += 1
      // The transaction may well have landed: say it could not be confirmed,
      // never that it failed.
      if (failedReads >= MAX_FAILED_READS || Date.now() >= deadline) {
        throw notConfirmed(error)
      }
      await sleep(CONFIRM_POLL_MS * Math.min(failedReads + 1, 4))
      continue
    }
    if (status?.err) throw new Error(appT('errors.paymentRejected'))
    if (status?.confirmationStatus === 'confirmed' || status?.confirmationStatus === 'finalized') {
      return signature
    }
    if (Date.now() >= deadline) throw notConfirmed()
    await sleep(CONFIRM_POLL_MS)
  }
}

/**
 * Whether `signature` reached the cluster without an error. Asked twice, a
 * moment apart, because a transaction sent a second ago may not show yet. A read
 * that fails counts as "not seen", so the caller keeps the error it has.
 */
export async function signatureLanded(
  client: SolanaClient,
  signature: string
): Promise<boolean> {
  const signatures = [signature] as unknown as Parameters<
    typeof client.rpc.getSignatureStatuses
  >[0]
  for (let attempt = 0; attempt < 2; attempt++) {
    if (attempt > 0) await sleep(CONFIRM_POLL_MS)
    try {
      const status = (await client.rpc
        .getSignatureStatuses(signatures, { searchTransactionHistory: true })
        .send()).value[0]
      if (status) return !status.err
    } catch {
      // Unreadable is not "landed"; try once more, then keep the caller's error.
    }
  }
  return false
}

/**
 * Hands a relayer-prepared transaction to the API to send, then waits for it.
 *
 * `relayerSignature` is the one `prepare` returned, which is also the
 * transaction's id. When the API reports a failure, the cluster is asked about
 * that id before the failure is believed: the API can lose its answer after the
 * bytes went out (its provider timed out, the retry's preflight then ran against
 * the state the transaction had already changed), and calling that "not sent"
 * sent people back to set an allowance that was already set.
 */
export async function settlePrepared(
  client: SolanaClient,
  relayerSignature: string,
  settle: () => Promise<string>
): Promise<string> {
  let signature: string
  try {
    signature = await settle()
  } catch (error) {
    if (!relayerSignature || !(await signatureLanded(client, relayerSignature))) throw error
    signature = relayerSignature
  }
  return await confirmSignature(client, signature)
}

/**
 * The id of a signed transaction: its first signature, which is the fee
 * payer's. Wire bytes start with the signature count (a compact-u16, one byte
 * below 128), then the 64-byte signatures.
 */
export function signatureOfWire(wire: ArrayLike<number>): string {
  const bytes = Uint8Array.from(wire as ArrayLike<number>)
  if (bytes.length < 65 || bytes[0] === 0 || bytes[0]! >= 0x80) {
    throw new Error('the signed transaction carries no signature')
  }
  return encodeBase58(bytes.slice(1, 65))
}

/**
 * The wallet-paid path: the wallet signs `wire`, and this page sends the bytes
 * through its own RPC and waits for them.
 *
 * Letting the wallet send was the problem. A wallet that sends a transaction
 * may change it first: Solflare appends its own priority fee (20,000 lamports
 * nobody asked for), and Phantom on Android failed its own simulation of what
 * it was about to send, so the allowance never left the phone. Asked only to sign, a wallet signs what the page built and simulated,
 * which is also the path every sponsored allowance takes.
 */
export async function signAndSendOurselves<Wire extends ArrayLike<number>>(
  client: SolanaClient,
  signTransactions: (wires: Wire[]) => Promise<readonly (ArrayLike<number> | undefined)[]>,
  wire: Wire
): Promise<string> {
  const [signed] = await signTransactions([wire])
  if (!signed) throw new Error('the wallet returned no signed transaction')
  const signature = signatureOfWire(signed)
  try {
    await client.rpc
      .sendTransaction(base64WireTransaction(signed) as Parameters<typeof client.rpc.sendTransaction>[0], {
        encoding: 'base64',
        preflightCommitment: 'confirmed'
      })
      .send()
  } catch (error) {
    // The bytes may have gone out before the answer was lost; the cluster says.
    if (!(await signatureLanded(client, signature))) throw error
  }
  return await confirmSignature(client, signature)
}

/** Signs one instruction with the session key and waits for it to land. */
export async function submitWithSession(
  client: SolanaClient,
  session: KeyPairSigner,
  instruction: Instruction
): Promise<string> {
  const { value: lifetime } = await client.rpc.getLatestBlockhash().send()
  const message = setTransactionMessageLifetimeUsingBlockhash(
    lifetime,
    setTransactionMessageFeePayerSigner(
      session,
      appendTransactionMessageInstruction(
        instruction,
        createTransactionMessage({ version: 0 })
      )
    )
  )

  const signed = await signTransactionMessageWithSigners(message)
  // The wire bytes are base64, and this RPC method does not assume it: the
  // overload without `encoding` is the deprecated base58 one, so omitting it
  // makes the node decode base64 as base58 and reject the send with
  // `invalid base58 encoding` before the transaction is ever simulated.
  const signature = await client.rpc
    .sendTransaction(getBase64EncodedWireTransaction(signed), { encoding: 'base64' })
    .send()

  return await confirmSignature(client, signature)
}

/** Lamports a sweep of this session key would hand back to the buyer. */
export async function sweepableSessionFloat(
  client: SolanaClient,
  sessionAddress: Address
): Promise<number> {
  const balance = Number(
    (await client.rpc.getBalance(sessionAddress, { commitment: 'confirmed' }).send()).value
  )
  return sweepableLamports(balance)
}

/**
 * Hands this device's session-key float back to the buyer. Returns `swept: 0`
 * when there is nothing to send, and throws only when the float is still there.
 */
export async function sweepSessionFloat(
  client: SolanaClient,
  buyer: Address
): Promise<{ swept: number, signature: string | null }> {
  const session = await peekSessionSigner(buyer)
  if (!session) return { swept: 0, signature: null }
  const swept = await sweepableSessionFloat(client, session.address)
  if (swept <= 0) return { swept: 0, signature: null }
  try {
    const signature = await submitWithSession(
      client,
      session,
      transferLamportsInstruction(session.address, buyer, swept)
    )
    return { swept, signature }
  } catch (error) {
    // A send can land and still time out in the confirmation poll below, and
    // reporting that as a failure would keep a key whose float has already
    // moved home — and show a retry for money that is back. The balance is the
    // truth; only a key that still holds a float failed to sweep.
    const left = await sweepableSessionFloat(client, session.address).catch(() => swept)
    if (left > 0) throw error
    return { swept, signature: null }
  }
}
