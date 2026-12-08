import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import {
  ABOUT_MARKDOWN,
  CONTACT_MARKDOWN,
  HOME_MARKDOWN,
  MARKDOWN_DOCUMENTS,
  documentFor,
  normalizePath,
  notFoundMarkdown,
  wantsMarkdown
} from './documents'

describe('wantsMarkdown', () => {
  it('answers a request that names Markdown', () => {
    expect(wantsMarkdown('text/markdown')).toBe(true)
    expect(wantsMarkdown('text/markdown; charset=utf-8')).toBe(true)
    expect(wantsMarkdown('text/markdown, text/html;q=0.9')).toBe(true)
    expect(wantsMarkdown('TEXT/MARKDOWN')).toBe(true)
  })

  it('leaves every other request on the HTML page', () => {
    // A browser sends this; a shell often sends nothing at all.
    expect(wantsMarkdown('text/html,application/xhtml+xml,*/*;q=0.8')).toBe(false)
    expect(wantsMarkdown('text/html')).toBe(false)
    expect(wantsMarkdown('*/*')).toBe(false)
    expect(wantsMarkdown('application/json')).toBe(false)
    expect(wantsMarkdown(undefined)).toBe(false)
    expect(wantsMarkdown('')).toBe(false)
  })

  it('honours q-values, including a refusal', () => {
    expect(wantsMarkdown('text/html, text/markdown;q=0.5')).toBe(false)
    expect(wantsMarkdown('text/html;q=0.1, text/markdown')).toBe(true)
    expect(wantsMarkdown('text/markdown;q=0')).toBe(false)
  })
})

describe('documentFor', () => {
  it('has a document for the negotiated routes', () => {
    expect(documentFor('/')).toBe(HOME_MARKDOWN)
    expect(documentFor('/about')).toBe(ABOUT_MARKDOWN)
    expect(documentFor('/contact')).toBe(CONTACT_MARKDOWN)
  })

  it('ignores a trailing slash, a query and a fragment', () => {
    expect(documentFor('/about/')).toBe(ABOUT_MARKDOWN)
    expect(documentFor('/about?ref=scan')).toBe(ABOUT_MARKDOWN)
    expect(documentFor('/?utm_source=agent')).toBe(HOME_MARKDOWN)
    expect(normalizePath('//')).toBe('/')
  })

  it('has none for a route that answers no Markdown', () => {
    expect(documentFor('/payment')).toBeNull()
    expect(documentFor('/learn/what-is-crypto')).toBeNull()
    expect(MARKDOWN_DOCUMENTS['/']).toBe(HOME_MARKDOWN)
  })

  it('says at least 500 characters on each page, starting with its title', () => {
    for (const document of Object.values(MARKDOWN_DOCUMENTS)) {
      expect(document.startsWith('# ')).toBe(true)
      expect(document.length).toBeGreaterThan(500)
      expect(document).not.toContain('\n\n\n')
    }
  })

  it('tells an agent when to use the product', () => {
    expect(HOME_MARKDOWN).toContain('## When to use this')
    expect(HOME_MARKDOWN).toContain('It is the wrong tool')
    expect(HOME_MARKDOWN).toContain('hello@payvand.app')
  })
})

/**
 * The questions the page asks, in the copy the page asks them with. The answers
 * are read from the locale rather than repeated here, so this fails the moment
 * the page's FAQ and the Markdown an agent receives drift apart.
 */
describe('the FAQ in the Markdown', () => {
  const faq = JSON.parse(
    readFileSync(new URL('../../i18n/locales/en.json', import.meta.url), 'utf8')
  ).home.faq as Record<string, string>
  const section = () => {
    const start = HOME_MARKDOWN.indexOf('## Questions people ask')
    return HOME_MARKDOWN.slice(start, HOME_MARKDOWN.indexOf('\n## ', start + 1))
  }
  // The document wraps its paragraphs; the answer is the same words whatever the
  // line breaks. Vue I18n spells a character that would otherwise be syntax as
  // `{'@'}`, so the locale file holds `hello{'@'}payvand.app` while the page and
  // this document show `hello@payvand.app` — compare what a reader sees.
  const flat = (text: string) =>
    text.replace(/\{'(.)'\}/g, '$1').replace(/\s+/g, ' ')

  it('asks every question the page asks, with its answer word for word', () => {
    for (let index = 1; index <= 11; index++) {
      expect(section()).toContain(`### ${faq[`q${index}`]}`)
      expect(flat(section())).toContain(flat(faq[`a${index}`]!))
    }
  })

  it('asks no question the page does not', () => {
    expect(section().match(/^### /gm) ?? []).toHaveLength(11)
  })
})

describe('notFoundMarkdown', () => {
  it('explains the miss and points at the machine-readable files', () => {
    const body = notFoundMarkdown('/__ora-404-probe-nvg8wb8f')

    expect(body.startsWith('# Not found')).toBe(true)
    expect(body.length).toBeGreaterThan(20)
    expect(body).toContain('/__ora-404-probe-nvg8wb8f')
    expect(body).toContain('[sitemap.xml](/sitemap.xml)')
    expect(body).toContain('[llms.txt](/llms.txt)')
    expect(body).toContain('[Contact](/contact)')
  })

  it('reports the path without its query', () => {
    expect(notFoundMarkdown('/nope?x=1')).toContain('`/nope`')
  })
})
