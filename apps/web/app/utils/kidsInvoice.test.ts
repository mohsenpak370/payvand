import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { verifyPaymentCode } from '~/composables/checkoutVerification'
import { createReference } from '~/composables/usePaymentProgram'
import { isKidsPath } from '#shared/kids'
import { createKidsInvoice, kidsInvoicePath, kidsInvoicePayload, readKidsInvoice } from './kidsInvoice'

beforeEach(() => vi.stubGlobal('appT', (key: string) => key))
afterEach(() => vi.unstubAllGlobals())

const seller = createReference()
const make = () => createKidsInvoice(seller, 'eurc', 2_000_000, 'devnet')

describe('a kids payment code', () => {
  it('passes the check every payment code passes, and is new each time', async () => {
    const invoice = await make()
    const [option] = await verifyPaymentCode(kidsInvoicePayload(invoice, 'devnet'))
    expect(option).toMatchObject({ currency: 'eurc', amount: 2_000_000, payment_pda: invoice.id })
    expect((await make()).id).not.toBe(invoice.id)
  })

  it('reads back from its link, with or without an origin', async () => {
    const invoice = await make()
    const path = kidsInvoicePath(invoice)
    expect(isKidsPath(path)).toBe(true)
    expect(await readKidsInvoice(path, 'devnet')).toEqual(invoice)
    expect(await readKidsInvoice(`https://example.com${path}`, 'devnet')).toEqual(invoice)
  })

  it('refuses a link with any detail changed, missing or repeated', async () => {
    const path = kidsInvoicePath(await make())
    const changed = [
      path.replace('amount=2000000', 'amount=1000000'),
      path.replace('coin=eurc', 'coin=usdc'),
      path.replace('coin=eurc', 'coin=sol'),
      path.replace('amount=2000000', 'amount=-1'),
      path.replace('&amount=2000000', ''),
      `${path}&amount=1000000`,
      path.replace(`wallet=${seller}`, `wallet=${createReference()}`),
      path.replace('/kids/practice', '/payment')
    ]
    for (const link of changed) expect(await readKidsInvoice(link, 'devnet'), link).toBeNull()
  })

  it('refuses the main app\'s codes and plain text', async () => {
    for (const text of ['', 'hello', '{"v":1}', `/p/${seller}?k=abc&usdc=1`, 'solana:abc']) {
      expect(await readKidsInvoice(text, 'devnet'), text).toBeNull()
    }
  })
})
