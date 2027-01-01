import { describe, expect, it } from 'vitest'
import { CONTACT_COUNTRY, CONTACT_EMAIL, PRODUCT_TERMS, SITE_NAME, canonicalPath } from '#shared/site'
import { blogIndexJsonLd, blogPostingJsonLd, guideJsonLd, homeJsonLd } from './schema'

const SITE_URL = 'https://payvand-app.vercel.app'

describe('canonicalPath', () => {
  it('drops trailing slashes but keeps the home page slash', () => {
    expect(canonicalPath('/')).toBe('/')
    expect(canonicalPath('/kids/')).toBe('/kids')
    expect(canonicalPath('/kids/practice///')).toBe('/kids/practice')
  })
})
const graph = () => homeJsonLd(SITE_URL)['@graph'] as Record<string, unknown>[]
const node = (type: string) => graph().find(entry => entry['@type'] === type)!

describe('guideJsonLd', () => {
  it('names the guide as an Article with its own title, description, and dates', () => {
    const data = guideJsonLd('What is Solana?', 'A short guide.', '2026-11-11', '2026-11-22')

    expect(data).toEqual({
      '@context': 'https://schema.org',
      '@type': 'Article',
      'headline': 'What is Solana?',
      'description': 'A short guide.',
      'datePublished': '2026-11-11',
      'dateModified': '2026-11-22'
    })
  })
})

describe('blogPostingJsonLd', () => {
  it('names a blog post with its canonical URL, language, dates and publisher', () => {
    const data = blogPostingJsonLd(SITE_URL, {
      title: 'A post',
      description: 'A short description.',
      path: '/de/blog/a-post',
      blogPath: '/de/blog',
      publishedAt: '2027-01-01',
      updatedAt: '2027-01-02',
      language: 'de-DE'
    })

    expect(data['@type']).toBe('BlogPosting')
    expect(data.headline).toBe('A post')
    expect(data.datePublished).toBe('2027-01-01')
    expect(data.dateModified).toBe('2027-01-02')
    expect(data.inLanguage).toBe('de-DE')
    expect(data.url).toBe(`${SITE_URL}/de/blog/a-post`)
    expect(data.mainEntityOfPage).toEqual({ '@type': 'WebPage', '@id': `${SITE_URL}/de/blog/a-post` })
    expect(data.publisher).toEqual(expect.objectContaining({ '@type': 'Organization', 'name': SITE_NAME }))
    expect(data.isPartOf).toEqual(expect.objectContaining({
      '@type': 'Blog',
      'url': `${SITE_URL}/de/blog`
    }))
  })
})

describe('blogIndexJsonLd', () => {
  it('lists the posts in the index with absolute URLs and the page language', () => {
    const data = blogIndexJsonLd(SITE_URL, {
      title: 'Blog',
      description: 'Notes.',
      path: '/fa/blog',
      language: 'fa-IR',
      posts: [
        { title: 'Post one', path: '/fa/blog/one', publishedAt: '2027-01-01' }
      ]
    })

    expect(data['@type']).toBe('Blog')
    expect(data.url).toBe(`${SITE_URL}/fa/blog`)
    expect(data.inLanguage).toBe('fa-IR')
    expect(data.blogPost).toEqual([{
      '@type': 'BlogPosting',
      'headline': 'Post one',
      'url': `${SITE_URL}/fa/blog/one`,
      'datePublished': '2027-01-01'
    }])
  })
})

describe('homeJsonLd', () => {
  it('is one graph a crawler can read in one pass', () => {
    const data = homeJsonLd(SITE_URL)

    expect(data['@context']).toBe('https://schema.org')
    expect(graph().map(entry => entry['@type'])).toEqual([
      'Organization',
      'WebSite',
      'SoftwareApplication'
    ])
  })

  it('identifies the organization with the contact details agents answer with', () => {
    const organization = node('Organization')

    expect(organization.name).toBe(SITE_NAME)
    expect(organization.url).toBe(`${SITE_URL}/`)
    expect(organization.description).toEqual(expect.any(String))

    const contact = organization.contactPoint as Record<string, unknown>
    expect(contact['@type']).toBe('ContactPoint')
    expect(contact.contactType).toEqual(expect.any(String))
    expect(contact.email).toBe(CONTACT_EMAIL)
    expect(contact.url).toBe(`${SITE_URL}/contact`)

    const address = organization.address as Record<string, unknown>
    expect(address['@type']).toBe('PostalAddress')
    expect(address.addressCountry).toBe(CONTACT_COUNTRY)
  })

  it('names the product and the terms someone would search for', () => {
    const app = node('SoftwareApplication')

    expect(app.name).toBe(SITE_NAME)
    expect(app.applicationCategory).toBe('FinanceApplication')
    expect(app.keywords).toBe(PRODUCT_TERMS.join(', '))
    expect(node('Organization').knowsAbout).toEqual([...PRODUCT_TERMS])

    const offer = app.offers as Record<string, unknown>
    expect(offer['@type']).toBe('Offer')
    expect(offer.price).toBe('0')
  })

  it('links the site to the organization rather than repeating it', () => {
    const website = node('WebSite')

    expect(website.publisher).toEqual({ '@id': `${SITE_URL}/#organization` })
    expect(website.inLanguage).toContain('en')
  })

  it('builds every URL from the configured origin', () => {
    const other = homeJsonLd('https://example.test/')
    const urls = (other['@graph'] as Record<string, unknown>[])
      .flatMap(entry => [entry.url, entry.logo])
      .filter(Boolean) as string[]

    expect(urls.length).toBeGreaterThan(2)
    expect(urls.every(url => url.startsWith('https://example.test/'))).toBe(true)
    expect(JSON.stringify(other)).not.toContain('//#')
  })
})
