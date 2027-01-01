/**
 * The blog exists in the same seven languages as the guides under /learn, with
 * the same slugs. English keeps `/blog/...`; the other six get a language
 * folder in front, `/<lang>/blog/...`, so search engines can index each
 * language on its own URL and the pages can point at each other with hreflang
 * links.
 */
import type { LearnLocale } from './learn'
import { LEARN_LOCALES } from './learn'

/** The Nuxt Content collection holding each language's blog posts. */
export const BLOG_COLLECTIONS = {
  en: 'blog',
  fa: 'blogFa',
  fr: 'blogFr',
  de: 'blogDe',
  es: 'blogEs',
  ja: 'blogJa',
  ko: 'blogKo'
} as const satisfies Record<LearnLocale, string>

/** Where a language's blog index lives. */
export function blogIndexPath(locale: LearnLocale): string {
  return locale === 'en' ? '/blog' : `/${locale}/blog`
}

/** Where one blog post lives in a language. */
export function blogPostPath(locale: LearnLocale, slug: string): string {
  return locale === 'en' ? `/blog/${slug}` : `/${locale}/blog/${slug}`
}

/** The raw Markdown address for a post, or for the index when no slug is given. */
export function blogMarkdownPath(locale: LearnLocale, slug?: string): string {
  const path = slug ? blogPostPath(locale, slug) : blogIndexPath(locale)
  return `/raw${path}.md`
}

/** The slug of a blog post path in any language. */
export function blogSlug(path: string): string {
  return path.replace(/^(?:\/[a-z]{2})?\/blog\//, '')
}

/**
 * Every language's address for one post, or for the index when no slug is
 * given, with English as the default fallback.
 */
export function blogAlternates(slug?: string): { hreflang: string, path: string }[] {
  const pathFor = (locale: LearnLocale) =>
    slug ? blogPostPath(locale, slug) : blogIndexPath(locale)
  return [
    ...LEARN_LOCALES.map(locale => ({ hreflang: locale.language, path: pathFor(locale.code) })),
    { hreflang: 'x-default', path: pathFor('en') }
  ]
}

/** The `<link rel="alternate">` tags for a blog page's head. */
export function blogAlternateLinks(siteUrl: string, slug?: string) {
  const origin = siteUrl.replace(/\/+$/, '')
  return blogAlternates(slug).map(entry => ({
    rel: 'alternate' as const,
    hreflang: entry.hreflang,
    href: `${origin}${entry.path}`
  }))
}
