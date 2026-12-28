import { beforeEach, describe, expect, it, vi } from 'vitest'
import { resolvePaymentCode } from './checkoutVerification'
import { parseQrPayload, paymentLinkPath, shortPaymentLink, type PaymentQrPayload } from './usePaymentApi'
import { createReference, derivePaymentPda, deriveTokenPaymentPda, mintForCurrency } from './usePaymentProgram'

const seller = createReference()
const reference = createReference()
const usdc = mintForCurrency('usdc', 'devnet')!
const eurc = mintForCurrency('eurc', 'devnet')!

async function invoice(paidTo = seller, sol = 48_000_000, tokens = 4_500_000): Promise<PaymentQrPayload> {
  const id = await derivePaymentPda(paidTo, reference, sol)
  return {
    v: 1,
    id,
    key: 'Kq3vN8xTz2a',
    seller: paidTo,
    reference,
    amount_lamports: sol,
    memo: '',
    name: 'Cake',
    description: 'گ'.repeat(300),
    options: [
      { currency: 'sol', mint: '', decimals: 9, amount: sol, payment_pda: id },
      {
        currency: 'usdc',
        mint: usdc,
        decimals: 6,
        amount: tokens,
        payment_pda: await deriveTokenPaymentPda(paidTo, reference, usdc, tokens)
      }
    ],
    cluster: 'devnet',
    endpoint: 'https://api.devnet.solana.com'
  }
}

const answers = (payload: PaymentQrPayload) => async () => ({ qrPayload: JSON.stringify(payload) })

beforeEach(() => {
  vi.stubGlobal('appT', (key: string) => key)
})

describe('a short payment link', () => {
  it('carries the id, the key and every price, and none of the text', async () => {
    const made = await invoice()
    const path = paymentLinkPath(JSON.stringify({ ...made, currency: 'eur', design: 'mint' }))
    expect(path).toBe(`/p/${made.id}?k=Kq3vN8xTz2a&sol=48000000&usdc=4500000&fiat=eur&design=mint`)
    expect(shortPaymentLink(`https://payvand.example${path}`)).toEqual({
      id: made.id,
      key: 'Kq3vN8xTz2a',
      prices: { sol: 48_000_000, usdc: 4_500_000 },
      fiat: 'eur',
      design: 'mint'
    })
  })

  it('keeps the long form for an invoice the API has no copy of', async () => {
    const { key: _key, ...old } = await invoice()
    const text = JSON.stringify(old)
    const path = paymentLinkPath(text)
    expect(shortPaymentLink(path)).toBeNull()
    expect(parseQrPayload(`https://payvand.example${path}`)).toEqual(old)
    const link = `https://payvand.example${path}`
    expect(await resolvePaymentCode(link, () => Promise.reject(new Error('asked')))).toBe(link)
  })

  it('is not one without its key, its prices, or with a price said twice', async () => {
    const { id } = await invoice()
    for (const query of ['', '?k=a', '?sol=1', '?k=a&sol=0', '?k=a&sol=1.5', '?k=a&sol=1&sol=2']) {
      expect(shortPaymentLink(`/p/${id}${query}`)).toBeNull()
    }
  })

  it('opens the full invoice', async () => {
    const made = await invoice()
    const code = await resolvePaymentCode(paymentLinkPath(JSON.stringify(made)), answers(made))
    expect(JSON.parse(code)).toEqual(made)
  })

  it('refuses a link whose price or currencies were edited', async () => {
    const made = await invoice()
    const path = paymentLinkPath(JSON.stringify(made))
    for (const edited of [
      path.replace('sol=48000000', 'sol=1'),
      path.replace('usdc=4500000', 'usdc=1'),
      path.replace('usdc=', 'eurc='),
      path.replace('&usdc=4500000', ''),
      `${path}&eurc=5`
    ]) {
      expect(edited).not.toBe(path)
      await expect(resolvePaymentCode(edited, answers(made))).rejects.toThrow('errors.detailsMismatch')
    }
  })

  it('refuses an answer that names another price, seller or token', async () => {
    const made = await invoice()
    const path = paymentLinkPath(JSON.stringify(made))
    const otherSeller = await invoice(createReference())
    const fakeToken = structuredClone(made)
    fakeToken.options![1]!.mint = eurc
    fakeToken.options![1]!.payment_pda = await deriveTokenPaymentPda(seller, reference, eurc, 4_500_000)
    for (const answer of [
      // Consistent in itself, at a price the link does not say.
      await invoice(seller, 48_000_000, 9_000_000),
      otherSeller,
      { ...otherSeller, id: made.id },
      { ...made, seller: otherSeller.seller },
      fakeToken
    ]) {
      await expect(resolvePaymentCode(path, answers(answer))).rejects.toThrow('errors.detailsMismatch')
    }
  })
})
