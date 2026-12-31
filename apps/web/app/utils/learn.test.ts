import { describe, expect, it } from 'vitest'
import {
  LEARN_COLLECTIONS,
  isLearnLocale,
  isLocalizedLearnLocale,
  learnAlternateLinks,
  learnAlternates,
  learnGuidePath,
  learnIndexPath,
  learnSlug
} from '#shared/learn'

describe('learn locales and URLs', () => {
  it('gives English the short address and the other six a language folder', () => {
    expect(learnIndexPath('en')).toBe('/learn')
    expect(learnIndexPath('fr')).toBe('/fr/learn')
    expect(learnGuidePath('en', 'what-is-solana')).toBe('/learn/what-is-solana')
    expect(learnGuidePath('fa', 'what-is-solana')).toBe('/fa/learn/what-is-solana')
  })

  it('reads the slug back from any language path', () => {
    expect(learnSlug('/learn/what-is-solana')).toBe('what-is-solana')
    expect(learnSlug('/de/learn/what-is-solana')).toBe('what-is-solana')
  })

  it('lists all seven languages and English as the default fallback', () => {
    const alternates = learnAlternates('what-is-solana')

    expect(alternates.map(entry => entry.hreflang)).toEqual([
      'en-US',
      'fa-IR',
      'fr-FR',
      'de-DE',
      'es-ES',
      'ja-JP',
      'ko-KR',
      'x-default'
    ])
    expect(alternates.map(entry => entry.path)).toEqual([
      '/learn/what-is-solana',
      '/fa/learn/what-is-solana',
      '/fr/learn/what-is-solana',
      '/de/learn/what-is-solana',
      '/es/learn/what-is-solana',
      '/ja/learn/what-is-solana',
      '/ko/learn/what-is-solana',
      '/learn/what-is-solana'
    ])
  })

  it('gives each index the same set of language addresses', () => {
    expect(learnAlternates().map(entry => entry.path)).toEqual([
      '/learn',
      '/fa/learn',
      '/fr/learn',
      '/de/learn',
      '/es/learn',
      '/ja/learn',
      '/ko/learn',
      '/learn'
    ])
  })

  it('recognises only the supported language codes', () => {
    expect(isLearnLocale('fr')).toBe(true)
    expect(isLearnLocale('en')).toBe(true)
    expect(isLearnLocale('xx')).toBe(false)
    expect(isLearnLocale(undefined)).toBe(false)
    expect(isLocalizedLearnLocale('fr')).toBe(true)
    expect(isLocalizedLearnLocale('en')).toBe(false)
    expect(isLocalizedLearnLocale('xx')).toBe(false)
    expect(Object.keys(LEARN_COLLECTIONS)).toHaveLength(7)
  })

  it('builds absolute hreflang link tags from the site origin', () => {
    const links = learnAlternateLinks('https://example.test/', 'what-is-solana')

    expect(links).toHaveLength(8)
    expect(links[0]).toEqual({
      rel: 'alternate',
      hreflang: 'en-US',
      href: 'https://example.test/learn/what-is-solana'
    })
    expect(links.at(-1)).toEqual({
      rel: 'alternate',
      hreflang: 'x-default',
      href: 'https://example.test/learn/what-is-solana'
    })
  })
})
