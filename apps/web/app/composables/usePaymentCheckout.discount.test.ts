import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { discountedLamports, type PaymentOption } from './usePaymentApi'
import { usePaymentCheckout } from './usePaymentCheckout'
import {
  mint,
  quoteFor,
  reference,
  seller,
  sendSilentTokenPayment,
  setupCheckout,
  teardownCheckout,
  tokenFloatTopUpInstructions
} from '../test-utils/usePaymentCheckout'
import { derivePaymentPda, deriveTokenPaymentPda } from './usePaymentProgram'

beforeEach(setupCheckout)
afterEach(teardownCheckout)

/**
 * A code that carries a discount prices itself at load: `applyDiscount` quotes
 * costs and budget for the discounted price. `load()` used to run that same pair
 * again, so a discounted checkout read the fee config and the allowance twice
 * before the buyer saw a price. These count both reads.
 */
describe('the quotes at load for a code that carries a discount', () => {
  const amount = 250_000
  let estimateInvoiceCosts: ReturnType<typeof vi.fn>
  let loadBudget: ReturnType<typeof vi.fn>
  let validateDiscount: ReturnType<typeof vi.fn>

  beforeEach(() => {
    // `load()` leaves a record poll behind; a faked clock keeps it from firing.
    vi.useFakeTimers()
    estimateInvoiceCosts = vi.fn(async () => quoteFor(false))
    loadBudget = vi.fn(async () => null)
    validateDiscount = vi.fn(async () => ({
      code: 'SAVE10',
      percent_off: 10,
      discounted_lamports: discountedLamports(amount, 10),
      saved_lamports: amount - discountedLamports(amount, 10)
    }))
    vi.stubGlobal('priceErrorMessage', (_: unknown, _t: unknown, fallback: string) => fallback)
    vi.stubGlobal('useInvoiceCosts', () => ({ estimateInvoiceCosts }))
    vi.stubGlobal('useBudget', () => ({
      loadBudget,
      loadTokenBudget: vi.fn(async () => null),
      sendSilentTokenPayment,
      tokenFloatTopUpInstructions
    }))
    vi.stubGlobal('unwrapQrText', (text: string) => text)
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  async function loadCode(
    discount?: { code: string, percent_off: number },
    options?: PaymentOption[]
  ) {
    const invoice = (await derivePaymentPda(seller, reference, amount)).toString()
    vi.stubGlobal('parseQrPayload', () => ({
      v: 1,
      id: invoice,
      seller,
      reference,
      amount_lamports: amount,
      memo: '',
      name: 'Discounted invoice',
      seller_user: 'seller-user-id',
      cluster: 'devnet',
      endpoint: 'https://api.devnet.solana.com',
      ...(discount ? { discount } : {}),
      ...(options ? { options } : {})
    }))
    vi.stubGlobal('usePaymentApi', () => ({ getPayment: async () => null, validateDiscount }))
    const checkout = usePaymentCheckout()
    await checkout.load('payvand://discounted')
    return checkout
  }

  it('quotes costs and budget once for a discounted checkout', async () => {
    const checkout = await loadCode({ code: 'SAVE10', percent_off: 10 })

    expect(checkout.discount.value?.code).toBe('SAVE10')
    expect(estimateInvoiceCosts).toHaveBeenCalledTimes(1)
    expect(loadBudget).toHaveBeenCalledTimes(1)
  })

  it('quotes costs and budget once on a full-price load too', async () => {
    await loadCode()

    expect(estimateInvoiceCosts).toHaveBeenCalledTimes(1)
    expect(loadBudget).toHaveBeenCalledTimes(1)
  })

  it('still quotes the full price when the carried code fails validation', async () => {
    validateDiscount.mockRejectedValueOnce(new Error('expired'))
    const checkout = await loadCode({ code: 'EXPIRED', percent_off: 10 })

    expect(checkout.discount.value).toBeNull()
    expect(estimateInvoiceCosts).toHaveBeenCalledTimes(1)
    expect(loadBudget).toHaveBeenCalledTimes(1)
  })

  describe('when the buyer switches currency', () => {
    const tokenAmount = 1_500_000
    const tooLarge = Object.assign(new Error('400'), {
      statusCode: 400,
      data: { code: 'discount_too_large' }
    })

    async function loadBoth() {
      return await loadCode({ code: 'SAVE10', percent_off: 10 }, [
        {
          currency: 'sol',
          mint: '',
          decimals: 9,
          amount,
          payment_pda: (await derivePaymentPda(seller, reference, amount)).toString()
        },
        {
          currency: 'usdc',
          mint,
          decimals: 6,
          amount: tokenAmount,
          payment_pda: (await deriveTokenPaymentPda(seller, reference, mint, tokenAmount)).toString()
        }
      ])
    }

    it('takes the percentage off the new currency and asks about the code in it', async () => {
      const checkout = await loadBoth()
      expect(checkout.payableAmount.value).toBe(225_000)

      await checkout.selectCurrency('usdc')

      expect(checkout.payableAmount.value).toBe(1_350_000)
      expect(checkout.activePda.value)
        .toBe((await deriveTokenPaymentPda(seller, reference, mint, 1_350_000)).toString())
      expect(validateDiscount).toHaveBeenLastCalledWith(expect.objectContaining({
        code: 'SAVE10', currency: 'usdc', price_lamports: tokenAmount
      }))
    })

    it('goes back to the full price when the new currency refuses the code', async () => {
      const checkout = await loadBoth()
      validateDiscount.mockRejectedValueOnce(tooLarge)

      await checkout.selectCurrency('usdc')

      expect(checkout.discount.value).toBeNull()
      expect(checkout.discountError.value).not.toBe('')
      expect(checkout.payableAmount.value).toBe(tokenAmount)
      expect(checkout.activePda.value)
        .toBe((await deriveTokenPaymentPda(seller, reference, mint, tokenAmount)).toString())
    })

    it('keeps the code when the check gets no answer', async () => {
      const checkout = await loadBoth()
      validateDiscount.mockRejectedValueOnce(new Error('offline'))

      await checkout.selectCurrency('usdc')

      expect(checkout.payableAmount.value).toBe(1_350_000)
    })

    it('asks again for a code whose answer was still on its way', async () => {
      const checkout = await loadBoth()
      checkout.clearDiscount()
      const preview = { code: 'SAVE10', percent_off: 10, discounted_lamports: 0, saved_lamports: 0 }
      let answer = (_: typeof preview) => {}
      validateDiscount.mockImplementationOnce(() => new Promise((resolve) => {
        answer = resolve
      }))
      checkout.discountInput.value = 'SAVE10'
      const first = checkout.applyDiscount()

      await checkout.selectCurrency('usdc')
      answer(preview)
      await first

      expect(checkout.payableAmount.value).toBe(1_350_000)
      expect(validateDiscount).toHaveBeenLastCalledWith(expect.objectContaining({ currency: 'usdc' }))
    })

    it('tries a refused code again in the new currency', async () => {
      validateDiscount.mockRejectedValueOnce(tooLarge)
      const checkout = await loadBoth()
      expect(checkout.discount.value).toBeNull()

      await checkout.selectCurrency('usdc')

      expect(checkout.discountError.value).toBe('')
      expect(checkout.payableAmount.value).toBe(1_350_000)
    })
  })
})
