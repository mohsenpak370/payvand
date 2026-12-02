import { describe, expect, it } from 'vitest'
import { reusableCodeId } from './usePaymentApi'

/**
 * A shop's permanent code is a link to `/r/<id>`, and the id is all it carries:
 * the invoice for this visit is minted when the link is opened. The scan page
 * used to feed the text to `parseQrPayload`, which looks for an invoice and
 * always fails, so a printed permanent code could be read by the camera and
 * still never open a payment. This is the check that sends it the other way.
 */
describe('reusableCodeId', () => {
  it('reads the id out of the printed link, with or without the origin', () => {
    const id = '3f9c1a7b2d4e5f60718293a4b5c6d7e8'
    expect(reusableCodeId(`https://payvand-app.vercel.app/r/${id}`)).toBe(id)
    expect(reusableCodeId(`  https://payvand-app.vercel.app/r/${id}  `)).toBe(id)
    expect(reusableCodeId(`https://payvand.example/shop/r/${id}/`)).toBe(id)
    expect(reusableCodeId(`https://payvand-app.vercel.app/en/r/${id}`)).toBe(id)
    expect(reusableCodeId(`/r/${id}`)).toBe(id)
    expect(reusableCodeId(`r/${id}`)).toBe(id)
  })

  it('ignores the query a link may carry', () => {
    const id = '3f9c1a7b2d'
    expect(reusableCodeId(`https://payvand-app.vercel.app/r/${id}?from=qr`)).toBe(id)
  })

  it('is not a one-time invoice link, an invoice, or a wallet code', () => {
    // A one-time invoice rides in the path as a token; that is `parseQrPayload`'s.
    expect(reusableCodeId('https://payvand-app.vercel.app/p/eyJ2IjoxfQ')).toBeNull()
    expect(reusableCodeId('{"v":1,"id":"x","seller":"y","reference":"z"}')).toBeNull()
    expect(reusableCodeId('solana:https://api.payvand.example/api/solana-pay/abc')).toBeNull()
    expect(reusableCodeId('https://payvand-app.vercel.app/scan')).toBeNull()
    expect(reusableCodeId('')).toBeNull()
    // Not a URL at all, so nothing to read out of it.
    expect(reusableCodeId('http://[::1')).toBeNull()
  })
})
