/**
 * The sitemap, and the list of pages it is built from.
 *
 * The pages are named in one place because two readers need the same list: the
 * crawler that fetches `/sitemap.xml`, and the person who adds a page and wants
 * it found. The guide paths are handed in by the route (they are markdown files
 * on disk at build time), so a new guide joins the sitemap without an edit here.
 */

export interface SitemapEntry {
  path: string
  /** `YYYY-MM-DD`: the day this build last changed the page. */
  lastmod: string
  priority: number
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

/** The sitemap's entries: the fixed pages, then this build's guides. */
export function sitemapEntries(lastmod: string, guides: string[] = []): SitemapEntry[] {
  return [
    ...SITE_PAGES.map(page => ({ ...page, lastmod })),
    ...guides.map(path => ({ path, lastmod, priority: 0.6 }))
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
 * what the sitemap protocol asks for.
 */
export function sitemapXml(siteUrl: string, entries: SitemapEntry[]): string {
  const origin = siteUrl.replace(/\/+$/, '')
  const urls = entries.map((entry) => {
    const loc = escapeXml(`${origin}${entry.path === '/' ? '/' : entry.path}`)
    return [
      '  <url>',
      `    <loc>${loc}</loc>`,
      `    <lastmod>${entry.lastmod}</lastmod>`,
      `    <priority>${entry.priority.toFixed(1)}</priority>`,
      '  </url>'
    ].join('\n')
  })
  return [
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">',
    ...urls,
    '</urlset>',
    ''
  ].join('\n')
}

/** Today, as the sitemap writes a date. */
export function sitemapDate(date: Date = new Date()): string {
  return date.toISOString().slice(0, 10)
}
