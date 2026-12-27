import { describe, expect, it } from 'vitest'
import {
  activeTemplateId,
  DEFAULT_SHOP_APPEARANCE,
  normalizeAccent,
  resolveShopAppearance,
  SHOP_TEMPLATES,
  shopAccentInk,
  shopAccentStyle,
  shopFontClass,
  shopPatternClass,
  shopSurfaceStyle
} from './shopTheme'

describe('resolveShopAppearance', () => {
  it('fills the classic defaults for a shop without a look', () => {
    expect(resolveShopAppearance(null)).toEqual(DEFAULT_SHOP_APPEARANCE)
    expect(resolveShopAppearance({})).toEqual(DEFAULT_SHOP_APPEARANCE)
  })

  it('keeps valid choices and replaces invalid ones', () => {
    expect(resolveShopAppearance({
      theme: 'soft',
      accent: '#BE185D',
      font: 'serif',
      layout: 'grid',
      pattern: 'beauty'
    })).toEqual({ theme: 'soft', accent: '#be185d', font: 'serif', layout: 'grid', pattern: 'beauty', color_mode: 'auto' })

    // A value outside a closed set or a colour that is not hex falls back
    // rather than reaching a style attribute.
    expect(resolveShopAppearance({
      theme: 'dark' as never,
      accent: 'red',
      font: 'comic' as never,
      layout: 'masonry' as never,
      pattern: 'plaid' as never
    })).toEqual(DEFAULT_SHOP_APPEARANCE)
  })
})

describe('activeTemplateId', () => {
  it('names the template a look matches exactly', () => {
    for (const template of SHOP_TEMPLATES) {
      expect(activeTemplateId(template)).toBe(template.id)
    }
  })

  it('is null once a seller changes one field away from every template', () => {
    const boutique = SHOP_TEMPLATES.find(template => template.id === 'boutique')!
    expect(activeTemplateId({ ...boutique, accent: '#111827' })).toBeNull()
  })

  it('gives every template a distinct look', () => {
    const looks = new Set(SHOP_TEMPLATES.map(template =>
      `${template.theme}|${template.accent}|${template.font}|${template.layout}`
    ))
    expect(looks.size).toBe(SHOP_TEMPLATES.length)
  })
})

describe('shopAccentStyle', () => {
  it('paints the primary scale from the accent and rejects a non-colour', () => {
    const style = shopAccentStyle('#047857')
    expect(style['--shop-accent']).toBe('#047857')
    expect(style['--shop-accent-ink']).toBe('#ffffff')
    expect(style['--ui-primary']).toBe('#047857')
    expect(style['--ui-color-primary-500']).toBe('#047857')
    expect(style['--ui-color-primary-50']).toContain('color-mix')

    expect(shopAccentStyle('red')['--shop-accent']).toBe(DEFAULT_SHOP_APPEARANCE.accent)
  })
})

describe('shopAccentInk', () => {
  it('uses white on dark accents and dark ink on pale ones', () => {
    expect(shopAccentInk('#3f65e8')).toBe('#ffffff')
    expect(shopAccentInk('#000000')).toBe('#ffffff')
    expect(shopAccentInk('#fef3c7')).toBe('#111827')
    expect(shopAccentInk('#ffffff')).toBe('#111827')
    expect(shopAccentInk('#0ea5e9')).toBe('#111827')
    expect(shopAccentInk('red')).toBe(shopAccentInk(DEFAULT_SHOP_APPEARANCE.accent))
  })
})

describe('normalizeAccent', () => {
  it('accepts only six-digit hex colours', () => {
    expect(normalizeAccent(' #AB12CD ')).toBe('#ab12cd')
    expect(normalizeAccent('#fff')).toBeNull()
    expect(normalizeAccent('javascript:alert(1)')).toBeNull()
    expect(normalizeAccent(null)).toBeNull()
  })
})

describe('shopPatternClass', () => {
  it('names the pattern class and leaves plain empty', () => {
    expect(shopPatternClass('none')).toBe('')
    expect(shopPatternClass('fashion')).toBe('shop-pattern shop-pattern-fashion')
    expect(shopPatternClass('beauty', 'bold')).toContain('shop-pattern-bold')
    expect(shopPatternClass('plaid')).toBe('')
  })
})

describe('shopFontClass', () => {
  it('maps each typeface to its family class', () => {
    expect(shopFontClass('sans')).toBe('font-sans')
    expect(shopFontClass('serif')).toBe('font-serif')
    expect(shopFontClass('mono')).toBe('font-mono')
    expect(shopFontClass('poppins')).toBe('font-shop-poppins')
    expect(shopFontClass('quicksand')).toBe('font-shop-quicksand')
    expect(shopFontClass('playfair')).toBe('font-shop-playfair')
    expect(shopFontClass('lora')).toBe('font-shop-lora')
    expect(shopFontClass('oswald')).toBe('font-shop-oswald')
  })
})

describe('shopSurfaceStyle', () => {
  it('leaves the classic page plain and washes the other two', () => {
    expect(shopSurfaceStyle('classic')).toEqual({})
    expect(shopSurfaceStyle('soft').backgroundImage).toContain('var(--shop-accent)')
    expect(shopSurfaceStyle('bold').backgroundImage).toContain('var(--shop-accent)')
  })
})
