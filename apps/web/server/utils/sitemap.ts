/**
 * The sitemap, and the list of pages it is built from.
 *
 * The pages are named in one place because two readers need the same list: the
 * crawler that fetches `/sitemap.xml`, and the person who adds a page and wants
 * it found. The guide paths are handed in by the route (they are markdown files
 * on disk at build time), so a new guide joins the sitemap without an edit here.
 */
import { LEARN_LOCALES, learnAlternates, learnIndexPath, learnSlug } from '#shared/learn'

export interface SitemapAlternate {
  hreflang: string
  path: string
}

export interface SitemapEntry {
  path: string
  /** `YYYY-MM-DD`: the day this build last changed the page. */
  lastmod: string
  priority: number
  /** The same page in every language, for the hreflang links in the XML. */
  alternates?: SitemapAlternate[]
}

/** The pages every deployment has, in the order a reader meets them. */
export const SITE_PAGES: { path: string, priority: number }[] = [
  { path: '/', priority: 1 },
  { path: '/payment', priority: 0.9 },
  { path: '/scan', priority: 0.9 },
  { path: '/about', priority: 0.7 },
  { path: '/contact', priority: 0.7 },
  { path: '/learn', priority: 0.8 },
  { path: '/privacy', priority: 0.4 },
  { path: '/terms', priority: 0.4 }
]

/** The guide indexes that live under a language prefix instead of `/learn`. */
const LOCALIZED_LEARN_INDEXES = LEARN_LOCALES
  .filter(locale => locale.code !== 'en')
  .map(locale => ({ path: learnIndexPath(locale.code), priority: 0.8 }))

/** The sitemap's entries: the fixed pages, the localized indexes, then the guides. */
export function sitemapEntries(lastmod: string, guides: string[] = []): SitemapEntry[] {
  return [
    ...SITE_PAGES.map(page => ({
      ...page,
      lastmod,
      ...(page.path === '/learn' ? { alternates: learnAlternates() } : {})
    })),
    ...LOCALIZED_LEARN_INDEXES.map(page => ({
      ...page,
      lastmod,
      alternates: learnAlternates()
    })),
    ...guides.map(path => ({
      path,
      lastmod,
      priority: 0.6,
      alternates: learnAlternates(learnSlug(path))
    }))
  ]
}

function escapeXml(value: string): string {
  return value
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&apos;')
}

/**
 * The sitemap XML. Every URL is absolute — a sitemap is read outside any page,
 * so a path would resolve against nothing — and `lastmod` is a date, which is
 * what the sitemap protocol asks for. A localized page also lists its siblings
 * as `xhtml:link` alternates, the same set its own `<link rel="alternate">`
 * tags carry.
 */
export function sitemapXml(siteUrl: string, entries: SitemapEntry[]): string {
  const origin = siteUrl.replace(/\/+$/, '')
  const absolute = (path: string) => escapeXml(`${origin}${path === '/' ? '/' : path}`)
  const urls = entries.map((entry) => {
    const alternates = (entry.alternates ?? []).map(alternate =>
      `    <xhtml:link rel="alternate" hreflang="${escapeXml(alternate.hreflang)}" href="${absolute(alternate.path)}"/>`
    )
    return [
      '  <url>',
      `    <loc>${absolute(entry.path)}</loc>`,
      `    <lastmod>${entry.lastmod}</lastmod>`,
      `    <priority>${entry.priority.toFixed(1)}</priority>`,
      ...alternates,
      '  </url>'
    ].join('\n')
  })
  return [
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">',
    ...urls,
    '</urlset>',
    ''
  ].join('\n')
}

/** Today, as the sitemap writes a date. */
export function sitemapDate(date: Date = new Date()): string {
  return date.toISOString().slice(0, 10)
}
