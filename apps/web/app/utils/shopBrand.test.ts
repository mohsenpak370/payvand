import { describe, expect, it } from 'vitest'
import { shopInitials, shopTint } from './shopBrand'

// The plate stands in for a picture, so it is what a menu shows when a shop
// has none or its link dies: the same shop has to look the same every time.

describe('shopTint', () => {
  it('gives one shop the same tint on every visit', () => {
    expect(shopTint('shop-1')).toBe(shopTint('shop-1'))
  })

  it('spreads different shops over the palette', () => {
    const tints = new Set(
      ['a', 'b', 'c', 'd', 'e', 'f', 'g'].map(seed => shopTint(seed))
    )
    expect(tints.size).toBeGreaterThan(1)
  })
})

describe('shopInitials', () => {
  it('takes one or two initials of a name', () => {
    expect(shopInitials('Corner Shop & Café')).toBe('CS')
    expect(shopInitials('Bakery')).toBe('B')
    expect(shopInitials('  flat   white  ')).toBe('FW')
  })

  it('still has a plate for a name without letters', () => {
    expect(shopInitials('   ')).toBe('·')
  })
})
