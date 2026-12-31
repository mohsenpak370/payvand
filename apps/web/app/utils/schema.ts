import {
  CONTACT_COUNTRY,
  CONTACT_EMAIL,
  PRODUCT_TERMS,
  SITE_NAME,
  SITE_SUMMARY
} from '#shared/site'

/**
 * The structured data the homepage carries, as one `@graph`.
 *
 * Three things are being told, because three different readers ask for them:
 * an assistant resolving the company (Organization, with the contact details a
 * "how do I reach them" answer needs), a search engine naming the site
 * (WebSite), and an agent deciding whether this is the tool for a job
 * (SoftwareApplication, with what it does and that it costs nothing).
 *
 * Every URL is absolute: a crawler parses this outside any page, so a relative
 * one would resolve to nothing.
 */
export function homeJsonLd(siteUrl: string) {
  // The configured origin may or may not carry its slash; the graph builds its
  // own, so one here would print `//#organization`.
  const origin = siteUrl.replace(/\/+$/, '')
  const url = `${origin}/`
  return {
    '@context': 'https://schema.org',
    '@graph': [
      {
        '@type': 'Organization',
        '@id': `${url}#organization`,
        'name': SITE_NAME,
        url,
        'logo': `${origin}/pwa-512x512.png`,
        'description': SITE_SUMMARY,
        // An agent answering "how do I contact them" reads this, not the page.
        'contactPoint': {
          '@type': 'ContactPoint',
          'contactType': 'customer support',
          'email': CONTACT_EMAIL,
          'url': `${origin}/contact`,
          'availableLanguage': ['English', 'Persian', 'German', 'French', 'Spanish', 'Japanese', 'Korean']
        },
        'address': {
          '@type': 'PostalAddress',
          'addressCountry': CONTACT_COUNTRY
        },
        'knowsAbout': [...PRODUCT_TERMS]
      },
      {
        '@type': 'WebSite',
        '@id': `${url}#website`,
        'name': SITE_NAME,
        url,
        'description': SITE_SUMMARY,
        'inLanguage': ['en', 'fa', 'de', 'fr', 'es', 'ja', 'ko'],
        'publisher': { '@id': `${url}#organization` }
      },
      {
        '@type': 'SoftwareApplication',
        '@id': `${url}#app`,
        'name': SITE_NAME,
        url,
        'description': SITE_SUMMARY,
        'applicationCategory': 'FinanceApplication',
        'applicationSubCategory': 'Payment terminal',
        'operatingSystem': 'Any (web browser)',
        'keywords': PRODUCT_TERMS.join(', '),
        'featureList': [
          'Create a QR payment code for any amount',
          'Accept SOL, USDC and EURC on Solana',
          'Scan a code and pay from a wallet',
          'Reusable codes for a shop counter',
          'A monthly allowance paid silently from a session key',
          'Network fees sponsored by the platform'
        ],
        'offers': {
          '@type': 'Offer',
          'price': '0',
          'priceCurrency': 'USD',
          'description': 'No monthly fee. A sale costs the network fee and receipt rent, or the 1% rate when that is larger, out of the seller\'s proceeds; the buyer pays the price only.'
        }
      }
    ]
  }
}

/**
 * The structured data one guide under /learn carries: an Article named by the
 * guide's own title, description, and dates. Search engines read it outside the
 * page, so it repeats those fields from the guide rather than the site's.
 */
export function guideJsonLd(
  title: string,
  description: string,
  publishedAt: string,
  updatedAt: string
) {
  return {
    '@context': 'https://schema.org',
    '@type': 'Article',
    'headline': title,
    'description': description,
    'datePublished': publishedAt,
    'dateModified': updatedAt
  }
}
