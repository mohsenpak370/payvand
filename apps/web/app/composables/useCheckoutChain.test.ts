import { describe, expect, it, vi } from 'vitest'
import { computed, ref } from 'vue'
import { useCheckoutChain } from './useCheckoutChain'
import type { PaymentQrPayload, PaymentRecord } from './usePaymentApi'

const PDA = '3rpBzUBbZPXFKhGywCRduD3hrREDjvDtaw2Mos2yUUPx'

/**
 * Plan 0030: a buyer back from paying in the wallet's own browser. iOS paused
 * the poll while the page was hidden, so the page reads at once instead of on
 * the next tick, and asks the chain as well, which leads the API there.
 */
describe('checking now on return', () => {
  it('reads the API and the chain without waiting for the poll', async () => {
    const getPayment = vi.fn(async () => ({ status: 'settled', settled_by: PDA }) as PaymentRecord)
    const getAccountInfo = vi.fn(() => ({ send: async () => ({ value: null }) }))
    const record = ref<PaymentRecord | null>({ status: 'pending', settled_by: null } as PaymentRecord)
    const chain = useCheckoutChain({
      payload: ref({ cluster: 'devnet', endpoint: '' } as PaymentQrPayload),
      record,
      settled: computed(() => record.value?.status === 'settled'),
      activePda: ref(PDA),
      options: computed(() => []),
      api: { getPayment } as never,
      client: { rpc: { getAccountInfo } } as never
    })

    chain.checkNow()
    await vi.waitFor(() => expect(record.value?.status).toBe('settled'))

    expect(getPayment).toHaveBeenCalledOnce()
    expect(getAccountInfo).toHaveBeenCalledOnce()
  })
})
