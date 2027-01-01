/**
 * The sitemap, and the list of pages it is built from.
 *
 * The pages are named in one place because two readers need the same list: the
 * crawler that fetches `/sitemap.xml`, and the person who adds a page and wants
 * it found. The guide paths are handed in by the route (they are markdown files
 * on disk at build time), so a new guide joins the sitemap without an edit here.
 */
import { LEARN_LOCALES, learnAlternates, learnIndexPath, learnSlug } from '#shared/learn'
import { blogAlternates, blogIndexPath, blogSlug } from '#shared/blog'
import { parseBlogMarkdown } from './blogMarkdown'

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

/** A blog post path, optionally with the date read from its frontmatter. */
export interface SitemapPost {
  path: string
  lastmod?: string
}

/** The pages every deployment has, in the order a reader meets them. */
export const SITE_PAGES: { path: string, priority: number }[] = [
  { path: '/', priority: 1 },
  { path: '/payment', priority: 0.9 },
  { path: '/scan', priority: 0.9 },
  { path: '/about', priority: 0.7 },
  { path: '/contact', priority: 0.7 },
  { path: '/learn', priority: 0.8 },
  { path: '/blog', priority: 0.7 },
  { path: '/kids', priority: 0.8 },
  { path: '/privacy', priority: 0.4 },
  { path: '/terms', priority: 0.4 }
]

/** The guide and blog indexes that live under a language prefix. */
const LOCALIZED_LEARN_INDEXES = LEARN_LOCALES
  .filter(locale => locale.code !== 'en')
  .map(locale => ({ path: learnIndexPath(locale.code), priority: 0.8 }))
const LOCALIZED_BLOG_INDEXES = LEARN_LOCALES
  .filter(locale => locale.code !== 'en')
  .map(locale => ({ path: blogIndexPath(locale.code), priority: 0.7 }))

/** The sitemap's entries: the fixed pages, the localized indexes, the guides and the blog posts. */
export function sitemapEntries(
  lastmod: string,
  guides: string[] = [],
  posts: (string | SitemapPost)[] = []
): SitemapEntry[] {
  return [
    ...SITE_PAGES.map(page => ({
      ...page,
      lastmod,
      ...(page.path === '/learn'
        ? { alternates: learnAlternates() }
        : page.path === '/blog' ? { alternates: blogAlternates() } : {})
    })),
    ...LOCALIZED_LEARN_INDEXES.map(page => ({
      ...page,
      lastmod,
      alternates: learnAlternates()
    })),
    ...LOCALIZED_BLOG_INDEXES.map(page => ({
      ...page,
      lastmod,
      alternates: blogAlternates()
    })),
    ...guides.map(path => ({
      path,
      lastmod,
      priority: 0.6,
      alternates: learnAlternates(learnSlug(path))
    })),
    ...posts.map((post) => {
      const entry = typeof post === 'string' ? { path: post } : post
      return {
        path: entry.path,
        lastmod: entry.lastmod ?? lastmod,
        priority: 0.6,
        alternates: blogAlternates(blogSlug(entry.path))
      }
    })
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

/** The `updatedAt` or `publishedAt` date in a markdown file's frontmatter. */
export function frontMatterDate(source: string, fallback?: string): string | undefined {
  const { updatedAt } = parseBlogMarkdown(source)
  return updatedAt || fallback
}
