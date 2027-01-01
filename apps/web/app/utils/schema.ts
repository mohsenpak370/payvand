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

/**
 * The structured data one blog post carries: a BlogPosting linked to its
 * canonical URL, its language, and the Payvand organization that published it.
 */
export function blogPostingJsonLd(
  siteUrl: string,
  post: {
    title: string
    description: string
    path: string
    blogPath: string
    publishedAt: string
    updatedAt: string
    language: string
  }
) {
  const origin = siteUrl.replace(/\/+$/, '')
  const url = `${origin}${post.path}`
  const organization = {
    '@type': 'Organization',
    '@id': `${origin}/#organization`,
    'name': SITE_NAME,
    'url': `${origin}/`,
    'logo': {
      '@type': 'ImageObject',
      'url': `${origin}/pwa-512x512.png`
    }
  }
  return {
    '@context': 'https://schema.org',
    '@type': 'BlogPosting',
    '@id': `${url}#article`,
    'headline': post.title,
    'description': post.description,
    'datePublished': post.publishedAt,
    'dateModified': post.updatedAt,
    'inLanguage': post.language,
    'url': url,
    'mainEntityOfPage': {
      '@type': 'WebPage',
      '@id': url
    },
    'author': organization,
    'publisher': organization,
    'isPartOf': {
      '@type': 'Blog',
      '@id': `${origin}${post.blogPath}#blog`,
      'name': `${SITE_NAME} blog`,
      'url': `${origin}${post.blogPath}`
    }
  }
}

/**
 * The structured data for a blog index: a Blog with its language and the posts
 * currently shown on the page.
 */
export function blogIndexJsonLd(
  siteUrl: string,
  index: {
    title: string
    description: string
    path: string
    language: string
    posts: { title: string, path: string, publishedAt: string }[]
  }
) {
  const origin = siteUrl.replace(/\/+$/, '')
  const url = `${origin}${index.path}`
  return {
    '@context': 'https://schema.org',
    '@type': 'Blog',
    '@id': `${url}#blog`,
    'name': index.title,
    'description': index.description,
    'url': url,
    'inLanguage': index.language,
    'publisher': {
      '@type': 'Organization',
      '@id': `${origin}/#organization`,
      'name': SITE_NAME,
      'url': `${origin}/`
    },
    'blogPost': index.posts.map(post => ({
      '@type': 'BlogPosting',
      'headline': post.title,
      'url': `${origin}${post.path}`,
      'datePublished': post.publishedAt
    }))
  }
}
