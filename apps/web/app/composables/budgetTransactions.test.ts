import type { SolanaClient } from '@vue-solana/nuxt'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { confirmSignature } from './budgetTransactions'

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

    await vi.advanceTimersByTimeAsync(1000)
    await expect(confirmation).resolves.toBe('signature')
    expect(send).toHaveBeenCalledTimes(2)
  })

  it('rejects a transaction that landed with an on-chain error', async () => {
    vi.stubGlobal('appT', (key: string) => key)
    const { client } = clientReturning([{ confirmationStatus: 'confirmed', err: { Custom: 1 } }])

    await expect(confirmSignature(client, 'signature')).rejects.toThrow('errors.paymentRejected')
  })
})
