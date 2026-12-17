import type { SolanaClient } from '@vue-solana/nuxt'
import { afterEach, describe, expect, it, vi } from 'vitest'
import {
  CONFIRM_POLL_MS,
  confirmSignature,
  settlePrepared,
  signAndSendOurselves,
  signatureOfWire
} from './budgetTransactions'

function clientReturning(
  statuses: Array<{ confirmationStatus?: string | null, err?: unknown }>
) {
  let index = 0
  const send = vi.fn(async () => ({
    value: [statuses[Math.min(index++, statuses.length - 1)]]
  }))
  const getSignatureStatuses = vi.fn(() => ({ send }))
  const client = { rpc: { getSignatureStatuses } } as unknown as SolanaClient
  return { client, getSignatureStatuses, send }
}

describe('confirmSignature', () => {
  afterEach(() => {
    vi.useRealTimers()
    vi.unstubAllGlobals()
  })

  it('waits for a confirmed status instead of stopping at processed', async () => {
    vi.useFakeTimers()
    const { client, getSignatureStatuses, send } = clientReturning([
      { confirmationStatus: 'processed', err: null },
      { confirmationStatus: 'confirmed', err: null }
    ])

    const confirmation = confirmSignature(client, 'signature')

    await vi.advanceTimersByTimeAsync(0)
    expect(send).toHaveBeenCalledTimes(1)
    expect(getSignatureStatuses).toHaveBeenCalledWith(
      ['signature'],
      { searchTransactionHistory: true }
    )

    await vi.advanceTimersByTimeAsync(CONFIRM_POLL_MS)
    await expect(confirmation).resolves.toBe('signature')
    expect(send).toHaveBeenCalledTimes(2)
  })

  it('rejects a transaction that landed with an on-chain error', async () => {
    vi.stubGlobal('appT', (key: string) => key)
    const { client } = clientReturning([{ confirmationStatus: 'confirmed', err: { Custom: 1 } }])

    await expect(confirmSignature(client, 'signature')).rejects.toThrow('errors.paymentRejected')
  })

  it('keeps waiting through status reads the RPC turns away', async () => {
    vi.useFakeTimers()
    vi.stubGlobal('appT', (key: string) => key)
    const busy = Object.assign(new Error('Solana error #8100002'), {
      context: { __code: 8100002, statusCode: 429 }
    })
    const send = vi.fn()
      .mockRejectedValueOnce(busy)
      .mockRejectedValueOnce(busy)
      .mockResolvedValue({ value: [{ confirmationStatus: 'confirmed', err: null }] })
    const client = {
      rpc: { getSignatureStatuses: vi.fn(() => ({ send })) }
    } as unknown as SolanaClient

    const confirmation = confirmSignature(client, 'signature')
    await vi.advanceTimersByTimeAsync(CONFIRM_POLL_MS * 10)

    // The transaction was on its way the whole time: a busy RPC is not a
    // failed allowance.
    await expect(confirmation).resolves.toBe('signature')
    expect(send).toHaveBeenCalledTimes(3)
  })

  it('reports a timeout, not a failure, when the reads keep failing', async () => {
    vi.useFakeTimers()
    vi.stubGlobal('appT', (key: string) => key)
    const send = vi.fn(async () => {
      throw new Error('Solana error #8100002')
    })
    const client = {
      rpc: { getSignatureStatuses: vi.fn(() => ({ send })) }
    } as unknown as SolanaClient

    const confirmation = confirmSignature(client, 'signature')
    const outcome = expect(confirmation).rejects.toMatchObject({
      code: 'TRANSACTION_TIMEOUT',
      message: 'errors.notConfirmed'
    })
    await vi.advanceTimersByTimeAsync(CONFIRM_POLL_MS * 40)
    await outcome
  })
})

describe('settlePrepared', () => {
  afterEach(() => {
    vi.useRealTimers()
    vi.unstubAllGlobals()
  })

  it('treats a refused settle whose transaction landed anyway as sent', async () => {
    // The API lost its answer after the bytes went out: the allowance is set,
    // and "not sent" would send the person back to set it again.
    const { client, getSignatureStatuses } = clientReturning([
      { confirmationStatus: 'confirmed', err: null }
    ])
    const settle = vi.fn(async () => {
      throw new Error('[POST] "/api/sponsor/budget/settle": 400')
    })

    await expect(settlePrepared(client, 'relayer-signature', settle)).resolves.toBe('relayer-signature')
    expect(getSignatureStatuses).toHaveBeenCalledWith(
      ['relayer-signature'],
      { searchTransactionHistory: true }
    )
  })

  it('keeps the settle error when the transaction is nowhere on the cluster', async () => {
    vi.useFakeTimers()
    const send = vi.fn(async () => ({ value: [null] }))
    const client = {
      rpc: { getSignatureStatuses: vi.fn(() => ({ send })) }
    } as unknown as SolanaClient
    const refused = new Error('The sponsored allowance was not accepted.')

    const settling = settlePrepared(client, 'relayer-signature', async () => {
      throw refused
    })
    const outcome = expect(settling).rejects.toBe(refused)
    await vi.advanceTimersByTimeAsync(CONFIRM_POLL_MS * 2)
    await outcome
    expect(send).toHaveBeenCalledTimes(2)
  })
})

describe('signAndSendOurselves', () => {
  afterEach(() => {
    vi.useRealTimers()
  })

  /** A one-signer wire: the count, a 64-byte signature, then a message. */
  function signedWire(fill: number) {
    return Uint8Array.from([1, ...new Array(64).fill(fill), 9, 9, 9])
  }

  it('asks the wallet only to sign, then sends the signed bytes itself', async () => {
    const signed = signedWire(7)
    const signature = signatureOfWire(signed)
    const sendTransaction = vi.fn(() => ({ send: async () => signature }))
    const statuses = vi.fn(async () => ({ value: [{ confirmationStatus: 'confirmed', err: null }] }))
    const client = {
      rpc: { sendTransaction, getSignatureStatuses: vi.fn(() => ({ send: statuses })) }
    } as unknown as SolanaClient
    const unsigned = new Uint8Array([1, 2, 3])
    const sign = vi.fn(async () => [signed])

    await expect(signAndSendOurselves(client, sign, unsigned)).resolves.toBe(signature)
    expect(sign).toHaveBeenCalledWith([unsigned])
    expect(sendTransaction).toHaveBeenCalledTimes(1)
    expect((sendTransaction.mock.calls[0] as unknown[])[1]).toMatchObject({ encoding: 'base64' })
  })

  it('counts a send whose answer was lost as sent when the cluster has it', async () => {
    const signed = signedWire(3)
    const signature = signatureOfWire(signed)
    const sendTransaction = vi.fn(() => ({
      send: async () => {
        throw new Error('Solana error #8100002')
      }
    }))
    const statuses = vi.fn(async () => ({ value: [{ confirmationStatus: 'confirmed', err: null }] }))
    const client = {
      rpc: { sendTransaction, getSignatureStatuses: vi.fn(() => ({ send: statuses })) }
    } as unknown as SolanaClient

    await expect(signAndSendOurselves(client, async () => [signed], new Uint8Array(1)))
      .resolves.toBe(signature)
  })

  it('reads the fee payer signature out of the wire bytes', () => {
    expect(signatureOfWire(signedWire(0))).toBe('1'.repeat(64))
    expect(() => signatureOfWire(new Uint8Array([0]))).toThrow()
  })
})
