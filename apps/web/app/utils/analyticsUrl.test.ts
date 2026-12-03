import { describe, expect, it } from 'vitest'
import { redactAnalyticsUrl } from './analyticsUrl'

const origin = 'https://payvand-app.vercel.app'

/**
 * A payment link carries the whole invoice — the seller's wallet, the amount,
 * the memo and their account id — and a reset link carries a live token. Web
 * Analytics would send every page's URL to Vercel, so what leaves the browser
 * is the page's shape, never what is in it.
 */
describe('redactAnalyticsUrl', () => {
  it('reports a payment link by its route, not its invoice', () => {
    const token = 'eyJ2IjoxLCJpZCI6IkJoN0N6S0ZwMnIzVzdnTXE4QndqbW9nSFlTVFRLZkZBUFhnYzJIeldSZGFnIn0'
    expect(redactAnalyticsUrl(`${origin}/p/${token}`)).toBe(`${origin}/p/[token]`)
  })

  it('drops the query and fragment, where invoices and reset tokens ride', () => {
    expect(redactAnalyticsUrl(`${origin}/pay?p=eyJ2IjoxfQ`)).toBe(`${origin}/pay`)
    expect(redactAnalyticsUrl(`${origin}/scan?p=eyJ2IjoxfQ#x`)).toBe(`${origin}/scan`)
    expect(redactAnalyticsUrl(`${origin}/reset-password?token=abc123`)).toBe(`${origin}/reset-password`)
  })

  it('reports codes and shops by route', () => {
    expect(redactAnalyticsUrl(`${origin}/r/3f9c1a7b2d`)).toBe(`${origin}/r/[id]`)
    expect(redactAnalyticsUrl(`${origin}/s/b7e2c4a19f3d4e8a`)).toBe(`${origin}/s/[id]`)
    expect(redactAnalyticsUrl(`${origin}/shops/b7e2c4a19f3d4e8a`)).toBe(`${origin}/shops/[id]`)
    expect(redactAnalyticsUrl(`${origin}/shops/b7e2c4a19f3d4e8a/products`)).toBe(`${origin}/shops/[id]/products`)
  })

  it('keeps pages that carry nothing as they are', () => {
    expect(redactAnalyticsUrl(`${origin}/`)).toBe(`${origin}/`)
    expect(redactAnalyticsUrl(`${origin}/learn/what-a-payment-costs`)).toBe(`${origin}/learn/what-a-payment-costs`)
    expect(redactAnalyticsUrl(`${origin}/shops`)).toBe(`${origin}/shops`)
  })

  it('sends nothing it cannot read', () => {
    expect(redactAnalyticsUrl('not a url')).toBeNull()
  })
})
