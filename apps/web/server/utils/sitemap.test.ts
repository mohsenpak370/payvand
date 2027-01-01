import { describe, expect, it } from 'vitest'
import { LEARN_LOCALES } from '#shared/learn'
import { SITE_PAGES, frontMatterDate, sitemapDate, sitemapEntries, sitemapXml } from './sitemap'

const SITE_URL = 'https://payvand-app.vercel.app'

describe('sitemapEntries', () => {
  it('lists the pages a reader can reach', () => {
    const entries = sitemapEntries('2026-11-29')
    const paths = entries.map(entry => entry.path)

    expect(paths).toContain('/')
    expect(paths).toContain('/about')
    expect(paths).toContain('/blog')
    expect(paths).toContain('/contact')
    expect(paths).toContain('/kids')
    expect(paths).toContain('/privacy')
    expect(paths).toContain('/terms')
    expect(new Set(paths).size).toBe(paths.length)
    expect(entries.every(entry => entry.lastmod === '2026-11-29')).toBe(true)
  })

  it('adds the build’s guides and the localized indexes without an edit to the list', () => {
    const entries = sitemapEntries('2026-11-29', [
      '/learn/what-is-crypto',
      '/fr/learn/what-is-crypto'
    ])

    expect(entries.map(entry => entry.path)).toContain('/learn/what-is-crypto')
    expect(entries.map(entry => entry.path)).toContain('/fr/learn/what-is-crypto')
    expect(entries.find(entry => entry.path === '/learn/what-is-crypto')?.priority).toBe(0.6)
    for (const { code } of LEARN_LOCALES) {
      expect(entries.map(entry => entry.path)).toContain(code === 'en' ? '/learn' : `/${code}/learn`)
    }
    // The localized indexes sit between the fixed pages and the guides.
    expect(entries.length).toBe(SITE_PAGES.length + (LEARN_LOCALES.length - 1) * 2 + 2)
  })

  it('adds blog posts and their language alternates', () => {
    const entries = sitemapEntries('2026-11-29', [], ['/blog/welcome-to-payvand', '/de/blog/welcome-to-payvand'])
    const post = entries.find(entry => entry.path === '/de/blog/welcome-to-payvand')
    const index = entries.find(entry => entry.path === '/blog')

    expect(post?.priority).toBe(0.6)
    expect(post?.alternates?.map(alternate => alternate.path)).toEqual([
      '/blog/welcome-to-payvand',
      '/fa/blog/welcome-to-payvand',
      '/fr/blog/welcome-to-payvand',
      '/de/blog/welcome-to-payvand',
      '/es/blog/welcome-to-payvand',
      '/ja/blog/welcome-to-payvand',
      '/ko/blog/welcome-to-payvand',
      '/blog/welcome-to-payvand'
    ])
    expect(index?.alternates?.map(alternate => alternate.path)).toContain('/fa/blog')
  })

  it('uses a blog post frontmatter date for its lastmod when one is given', () => {
    const entries = sitemapEntries('2026-11-29', [], [
      { path: '/blog/welcome-to-payvand', lastmod: '2027-01-01' },
      '/de/blog/welcome-to-payvand'
    ])

    expect(entries.find(entry => entry.path === '/blog/welcome-to-payvand')?.lastmod).toBe('2027-01-01')
    expect(entries.find(entry => entry.path === '/de/blog/welcome-to-payvand')?.lastmod).toBe('2026-11-29')
  })

  it('marks every language of a guide and its index for hreflang', () => {
    const entries = sitemapEntries('2026-11-29', ['/learn/what-is-crypto', '/de/learn/what-is-crypto'])
    const guide = entries.find(entry => entry.path === '/de/learn/what-is-crypto')!
    const index = entries.find(entry => entry.path === '/learn')!

    expect(guide.alternates?.map(alternate => alternate.path)).toEqual([
      '/learn/what-is-crypto',
      '/fa/learn/what-is-crypto',
      '/fr/learn/what-is-crypto',
      '/de/learn/what-is-crypto',
      '/es/learn/what-is-crypto',
      '/ja/learn/what-is-crypto',
      '/ko/learn/what-is-crypto',
      '/learn/what-is-crypto'
    ])
    expect(guide.alternates?.map(alternate => alternate.hreflang)).toEqual([
      'en-US',
      'fa-IR',
      'fr-FR',
      'de-DE',
      'es-ES',
      'ja-JP',
      'ko-KR',
      'x-default'
    ])
    expect(index.alternates?.map(alternate => alternate.path)).toEqual([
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
})

describe('sitemapXml', () => {
  it('is a sitemap: absolute URLs, a date, and the protocol namespace', () => {
    const xml = sitemapXml(SITE_URL, sitemapEntries('2026-11-29', ['/learn/what-is-crypto']))

    expect(xml.startsWith('<?xml version="1.0" encoding="UTF-8"?>\n')).toBe(true)
    expect(xml).toContain('<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">')
    expect(xml).toContain('<loc>https://payvand-app.vercel.app/about</loc>')
    expect(xml).toContain('<loc>https://payvand-app.vercel.app/kids</loc>')
    expect(xml).toContain('<loc>https://payvand-app.vercel.app/learn/what-is-crypto</loc>')
    expect(xml).toContain('<xhtml:link rel="alternate" hreflang="fr-FR" href="https://payvand-app.vercel.app/fr/learn/what-is-crypto"/>')
    expect(xml).toContain('<xhtml:link rel="alternate" hreflang="x-default" href="https://payvand-app.vercel.app/learn/what-is-crypto"/>')
    // The homepage is the origin with a slash, not the origin with nothing.
    expect(xml).toContain('<loc>https://payvand-app.vercel.app/</loc>')
    expect(xml).toContain('<lastmod>2026-11-29</lastmod>')
    expect(xml).toContain('<priority>1.0</priority>')
    expect(xml.trimEnd().endsWith('</urlset>')).toBe(true)
  })

  it('does not care whether the configured origin has a trailing slash', () => {
    const withSlash = sitemapXml(`${SITE_URL}/`, sitemapEntries('2026-11-29'))
    const without = sitemapXml(SITE_URL, sitemapEntries('2026-11-29'))

    expect(withSlash).toBe(without)
    expect(withSlash).not.toContain('vercel.app//')
  })

  it('escapes what XML reserves', () => {
    const xml = sitemapXml('https://example.test/?a=1&b=2', [
      { path: '/x<y', lastmod: '2026-11-29', priority: 0.5 }
    ])

    expect(xml).toContain('<loc>https://example.test/?a=1&amp;b=2/x&lt;y</loc>')
  })
})

describe('sitemapDate', () => {
  it('writes the day, not a timestamp', () => {
    expect(sitemapDate(new Date('2026-11-29T23:59:00Z'))).toBe('2026-11-29')
  })
})

describe('frontMatterDate', () => {
  const source = '---\ntitle: A post\npublishedAt: 2026-11-11\nupdatedAt: 2026-12-01\n---\nBody'

  it('prefers updatedAt and falls back to publishedAt or the given date', () => {
    expect(frontMatterDate(source)).toBe('2026-12-01')
    expect(frontMatterDate('---\npublishedAt: 2026-11-11\n---\n')).toBe('2026-11-11')
    expect(frontMatterDate('No frontmatter', '2026-11-29')).toBe('2026-11-29')
  })
})
