import { describe, expect, it } from 'vitest'
import { reusableCodeId, shopMenuId } from './usePaymentApi'

/**
 * A shop's own code is a link to `/s/<id>`: it opens the menu, and the buyer
 * picks what to pay for there. The scan page used to read any link it did not
 * know as an invoice token, so Payvand's own scanner rejected the very code a
 * shop prints for its counter while a phone's camera app opened it fine.
 */
describe('shopMenuId', () => {
  it('reads the shop id out of the printed link, with or without the origin', () => {
    const id = 'b7e2c4a19f3d4e8a'
    expect(shopMenuId(`https://payvand-app.vercel.app/s/${id}`)).toBe(id)
    expect(shopMenuId(`  https://payvand-app.vercel.app/s/${id}/  `)).toBe(id)
    expect(shopMenuId(`https://payvand-app.vercel.app/s/${id}?from=qr`)).toBe(id)
    expect(shopMenuId(`/s/${id}`)).toBe(id)
  })

  it('is not a permanent code, a one-time invoice, or a wallet code', () => {
    expect(shopMenuId('https://payvand-app.vercel.app/r/3f9c1a7b2d')).toBeNull()
    expect(shopMenuId('https://payvand-app.vercel.app/p/eyJ2IjoxfQ')).toBeNull()
    expect(shopMenuId('{"v":1,"id":"x","seller":"y","reference":"z"}')).toBeNull()
    expect(shopMenuId('solana:https://api.payvand.example/api/solana-pay/abc')).toBeNull()
    expect(shopMenuId('https://payvand-app.vercel.app/shops/abc')).toBeNull()
    expect(shopMenuId('')).toBeNull()
  })

  it('leaves a permanent code to its own reader', () => {
    expect(reusableCodeId('https://payvand-app.vercel.app/s/b7e2c4a19f3d4e8a')).toBeNull()
  })
})
