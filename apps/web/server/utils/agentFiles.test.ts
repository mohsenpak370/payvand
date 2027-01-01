import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { CONTACT_EMAIL } from '#shared/site'

const read = (path: string) => readFileSync(new URL(`../../public/${path}`, import.meta.url), 'utf8')

describe('llms.txt', () => {
  const text = read('llms.txt')

  it('opens the way the format asks: a title and a summary', () => {
    const lines = text.split('\n')

    expect(lines[0]).toBe('# Payvand')
    expect(text).toMatch(/^> .+/m)
  })

  it('says when to use it, and when not to', () => {
    expect(text).toContain('## When to use Payvand')
    expect(text).toContain('Use it when the job is')
    expect(text).toContain('Do **not** use it')
  })

  it('points at the sitemap and the contact an agent can quote', () => {
    expect(text).toContain('https://payvand-app.vercel.app/sitemap.xml')
    expect(text).toContain(CONTACT_EMAIL)
  })

  it('does not claim there is real money on this test deployment', () => {
    expect(text).toContain('test network')
  })

  it('points LLM readers at the blog and its raw Markdown', () => {
    expect(text).toContain('## Blog')
    expect(text).toContain('https://payvand-app.vercel.app/blog')
    expect(text).toContain('https://payvand-app.vercel.app/raw/blog.md')
    expect(text).toContain('/raw/<lang>/blog/<slug>.md')
  })

  it('lists the blog posts with absolute page and Markdown links', () => {
    expect(text).toContain('### Posts')
    expect(text).toContain('[How blockchain and crypto can empower people](https://payvand-app.vercel.app/blog/how-crypto-can-empower-people)')
    expect(text).toContain('[Quantum computers and Solana: the threat and the plan](https://payvand-app.vercel.app/blog/quantum-computing-and-solana)')
    expect(text).toContain('https://payvand-app.vercel.app/raw/blog/how-crypto-can-empower-people.md')
    expect(text).toContain('https://payvand-app.vercel.app/raw/blog/quantum-computing-and-solana.md')
  })
})

describe('robots.txt', () => {
  const text = read('robots.txt')

  it('lets crawlers in and names the sitemap', () => {
    expect(text).toContain('User-agent: *')
    expect(text).toContain('Allow: /')
    expect(text).toContain('Sitemap: https://payvand-app.vercel.app/sitemap.xml')
  })
})
