import { describe, expect, it } from 'vitest'
import { isHandheld, walletBrowseLinks } from './walletBrowse'

describe('walletBrowseLinks', () => {
  it('opens the exact checkout page in each wallet, with the site as referrer', () => {
    const page = 'https://payvand.app/p/eyJ2IjoxfQ?x=1'
    expect(walletBrowseLinks(page)).toEqual([
      {
        wallet: 'Phantom',
        href: 'https://phantom.app/ul/browse/https%3A%2F%2Fpayvand.app%2Fp%2FeyJ2IjoxfQ%3Fx%3D1?ref=https%3A%2F%2Fpayvand.app'
      },
      {
        wallet: 'Solflare',
        href: 'https://solflare.com/ul/v1/browse/https%3A%2F%2Fpayvand.app%2Fp%2FeyJ2IjoxfQ%3Fx%3D1?ref=https%3A%2F%2Fpayvand.app'
      }
    ])
  })
})

describe('isHandheld', () => {
  it('tells a phone from a desktop', () => {
    expect(isHandheld('Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)')).toBe(true)
    expect(isHandheld('Mozilla/5.0 (Linux; Android 15; Pixel 9)')).toBe(true)
    expect(isHandheld('Mozilla/5.0 (Macintosh; Intel Mac OS X 15_0)')).toBe(false)
  })
})
