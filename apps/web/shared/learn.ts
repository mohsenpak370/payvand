/**
 * The guides under /learn exist in seven languages with the same slugs. English
 * keeps the short `/learn/...` address; the other six get a language folder in
 * front, `/<lang>/learn/...`, so search engines can index each language on its
 * own URL and the pages can point at each other with hreflang links.
 */

export type LearnLocale = 'en' | 'fa' | 'fr' | 'de' | 'es' | 'ja' | 'ko'

/** The language codes and the `language` value each hreflang link carries. */
export const LEARN_LOCALES: readonly { code: LearnLocale, language: string }[] = [
  { code: 'en', language: 'en-US' },
  { code: 'fa', language: 'fa-IR' },
  { code: 'fr', language: 'fr-FR' },
  { code: 'de', language: 'de-DE' },
  { code: 'es', language: 'es-ES' },
  { code: 'ja', language: 'ja-JP' },
  { code: 'ko', language: 'ko-KR' }
]

/** The Nuxt Content collection holding each language's guides. */
export const LEARN_COLLECTIONS = {
  en: 'learn',
  fa: 'learnFa',
  fr: 'learnFr',
  de: 'learnDe',
  es: 'learnEs',
  ja: 'learnJa',
  ko: 'learnKo'
} as const satisfies Record<LearnLocale, string>

export function isLearnLocale(value: unknown): value is LearnLocale {
  return typeof value === 'string' && LEARN_LOCALES.some(locale => locale.code === value)
}

/** True for a language folder (`fa`, `fr`, `de`, `es`, `ja`, `ko`), not English. */
export function isLocalizedLearnLocale(value: unknown): value is Exclude<LearnLocale, 'en'> {
  return value !== 'en' && isLearnLocale(value)
}

/** Where a language's guide index lives. */
export function learnIndexPath(locale: LearnLocale): string {
  return locale === 'en' ? '/learn' : `/${locale}/learn`
}

/** Where one guide lives in a language. */
export function learnGuidePath(locale: LearnLocale, slug: string): string {
  return locale === 'en' ? `/learn/${slug}` : `/${locale}/learn/${slug}`
}

/** The slug of a guide path in any language. */
export function learnSlug(path: string): string {
  return path.replace(/^(?:\/[a-z]{2})?\/learn\//, '')
}

/**
 * Every language's address for one guide, or for the index when no slug is
 * given, with English as the default fallback.
 */
export function learnAlternates(slug?: string): { hreflang: string, path: string }[] {
  const pathFor = (locale: LearnLocale) =>
    slug ? learnGuidePath(locale, slug) : learnIndexPath(locale)
  return [
    ...LEARN_LOCALES.map(locale => ({ hreflang: locale.language, path: pathFor(locale.code) })),
    { hreflang: 'x-default', path: pathFor('en') }
  ]
}

/** The `<link rel="alternate">` tags for a learn page's head. */
export function learnAlternateLinks(siteUrl: string, slug?: string) {
  const origin = siteUrl.replace(/\/+$/, '')
  return learnAlternates(slug).map(entry => ({
    rel: 'alternate' as const,
    hreflang: entry.hreflang,
    href: `${origin}${entry.path}`
  }))
}
