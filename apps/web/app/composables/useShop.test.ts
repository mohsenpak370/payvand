import { describe, expect, it } from 'vitest'
import type { Product, ProductVariant } from '#shared/shop'
import { resolveAcceptedCurrencies } from '#shared/shop'
import { cartDisplayTotals, filterProducts, hasProductImages, sortProducts } from './useShop'

/**
 * The shop page narrows its menu as the buyer types, so what counts as a match
 * is worth pinning: a size or a fabric is part of the item, not a separate
 * search field the buyer has to know about.
 */

function variant(name: string): ProductVariant {
  return {
    id: `${name}-v`,
    name,
    price_lamports: 1_000_000,
    resolved_price_lamports: 1_000_000,
    is_default: true,
    created_at_unix: 0
  }
}

function product(id: string, name: string, category: string, details = '', options = ['Default']): Product {
  return {
    id,
    shop_id: 'shop',
    name,
    details,
    category,
    image_url: '',
    price_lamports: 1_000_000,
    variants: options.map(variant),
    default_variant_id: `${options[0]}-v`,
    created_at_unix: 0
  }
}

const hoody = product('1', 'Hoody', 'Tops', 'Heavy cotton, unisex fit', ['Small', 'Large'])
const cap = product('2', 'Cap', 'Accessories', 'One size')
const mug = product('3', 'Mug', '', 'Stoneware')
const menu = [hoody, cap, mug]

const names = (products: Product[]) => products.map(item => item.name)

describe('filterProducts', () => {
  it('keeps the whole menu for an empty search', () => {
    expect(names(filterProducts(menu, ''))).toEqual(['Hoody', 'Cap', 'Mug'])
    expect(names(filterProducts(menu, '   '))).toEqual(['Hoody', 'Cap', 'Mug'])
  })

  it('matches a name, a detail line, a heading or an option, ignoring case', () => {
    expect(names(filterProducts(menu, 'hood'))).toEqual(['Hoody'])
    expect(names(filterProducts(menu, 'COTTON'))).toEqual(['Hoody'])
    expect(names(filterProducts(menu, 'large'))).toEqual(['Hoody'])
    expect(names(filterProducts(menu, 'accessories'))).toEqual(['Cap'])
  })

  it('narrows to one shelf, and to nothing when the two disagree', () => {
    expect(names(filterProducts(menu, '', 'Accessories'))).toEqual(['Cap'])
    expect(names(filterProducts(menu, '', ''))).toEqual(['Hoody', 'Cap', 'Mug'])
    expect(filterProducts(menu, 'mug', 'Tops')).toEqual([])
  })

  it('reports no match rather than the whole menu', () => {
    expect(filterProducts(menu, 'nonexistent')).toEqual([])
  })
})

describe('sortProducts', () => {
  const priced = [
    { ...product('1', 'Hoody', 'Tops'), price_lamports: 3_000_000 },
    { ...product('2', 'Cap', 'Accessories'), price_lamports: 1_000_000 },
    { ...product('3', 'Mug', ''), price_lamports: 2_000_000 }
  ]

  it('keeps the seller\'s order, and never rearranges the list it was given', () => {
    expect(names(sortProducts(priced, 'menu'))).toEqual(['Hoody', 'Cap', 'Mug'])
    expect(names(priced)).toEqual(['Hoody', 'Cap', 'Mug'])
  })

  it('orders by the price the menu shows, both ways', () => {
    expect(names(sortProducts(priced, 'price-asc'))).toEqual(['Cap', 'Mug', 'Hoody'])
    expect(names(sortProducts(priced, 'price-desc'))).toEqual(['Hoody', 'Mug', 'Cap'])
  })

  it('orders by name', () => {
    expect(names(sortProducts(priced, 'name'))).toEqual(['Cap', 'Hoody', 'Mug'])
  })
})

describe('resolveAcceptedCurrencies', () => {
  it('drops unknown or repeated currencies and always includes the pricing one', () => {
    expect(resolveAcceptedCurrencies(undefined, 'usdc')).toEqual(['usdc'])
    expect(resolveAcceptedCurrencies(['SOL', 'usdc', 'sol', 'gbp'], 'usdc')).toEqual(['sol', 'usdc'])
    expect(resolveAcceptedCurrencies(['sol'], 'eurc')).toEqual(['eurc', 'sol'])
  })
})

describe('cartDisplayTotals', () => {
  it('shows every digit, and a discount that is their difference', () => {
    expect(cartDisplayTotals(662_640, 596_376, 'eurc')).toEqual({
      subtotal: '0.66264 EURC',
      saved: '−0.066264 EURC',
      total: '0.596376 EURC'
    })
  })

  it('keeps whole SOL amounts unchanged', () => {
    expect(cartDisplayTotals(3_000_000_000, 2_700_000_000, 'sol')).toEqual({
      subtotal: '3 SOL',
      saved: '−0.30 SOL',
      total: '2.70 SOL'
    })
  })

  it('shows a small SOL discount, and no minus sign without one', () => {
    expect(cartDisplayTotals(32_000_000, 28_800_000, 'sol')).toEqual({
      subtotal: '0.032 SOL',
      saved: '−0.0032 SOL',
      total: '0.0288 SOL'
    })
    expect(cartDisplayTotals(32_000_000, 32_000_000, 'sol').saved).toBe('0 SOL')
  })
})

describe('hasProductImages', () => {
  it('shows pictures for the whole menu once one product has one', () => {
    expect(hasProductImages(menu)).toBe(false)
    const pictured = [
      ...menu,
      { ...hoody, image_url: 'https://img.example/hoody.jpg' }
    ]
    expect(hasProductImages(pictured)).toBe(true)
  })
})
