import { describe, expect, it } from 'vitest'
import {
  parseBlogMarkdown,
  renderBlogIndexMarkdown,
  renderBlogPostMarkdown
} from './blogMarkdown'

const SOURCE = `---
title: A post
description: A short description.
publishedAt: 2027-01-01
updatedAt: 2027-01-02
---

Hello **world**.
`

describe('parseBlogMarkdown', () => {
  it('reads frontmatter fields and removes the frontmatter from the body', () => {
    expect(parseBlogMarkdown(SOURCE)).toEqual({
      title: 'A post',
      description: 'A short description.',
      publishedAt: '2027-01-01',
      updatedAt: '2027-01-02',
      body: 'Hello **world**.'
    })
  })

  it('falls back to the published date when updatedAt is missing', () => {
    const post = parseBlogMarkdown('---\ntitle: A post\npublishedAt: 2027-01-01\n---\nBody')
    expect(post.updatedAt).toBe('2027-01-01')
  })
})

describe('renderBlogPostMarkdown', () => {
  it('starts with the title and description and keeps the body and links', () => {
    const markdown = renderBlogPostMarkdown({
      ...parseBlogMarkdown(SOURCE),
      canonicalUrl: 'https://payvand-app.vercel.app/blog/a-post',
      markdownUrl: 'https://payvand-app.vercel.app/raw/blog/a-post.md'
    })

    expect(markdown.startsWith('# A post\n\n> A short description.')).toBe(true)
    expect(markdown).toContain('Published: 2027-01-01')
    expect(markdown).toContain('Updated: 2027-01-02')
    expect(markdown).toContain('Canonical: https://payvand-app.vercel.app/blog/a-post')
    expect(markdown).toContain('Markdown: https://payvand-app.vercel.app/raw/blog/a-post.md')
    expect(markdown).toContain('Hello **world**.')
    expect(markdown).not.toContain('publishedAt:')
  })
})

describe('renderBlogIndexMarkdown', () => {
  it('lists every post with HTML and Markdown links', () => {
    const markdown = renderBlogIndexMarkdown({
      title: 'Blog',
      description: 'Notes.',
      url: 'https://payvand-app.vercel.app/fa/blog',
      markdownUrl: 'https://payvand-app.vercel.app/raw/fa/blog.md',
      posts: [{
        ...parseBlogMarkdown(SOURCE),
        url: 'https://payvand-app.vercel.app/fa/blog/a-post',
        markdownUrl: 'https://payvand-app.vercel.app/raw/fa/blog/a-post.md'
      }]
    })

    expect(markdown.startsWith('# Blog\n\n> Notes.')).toBe(true)
    expect(markdown).toContain('## [A post](https://payvand-app.vercel.app/fa/blog/a-post)')
    expect(markdown).toContain('A short description.')
    expect(markdown).toContain('Markdown: https://payvand-app.vercel.app/raw/fa/blog/a-post.md')
    expect(markdown).toContain('Posts: 1')
  })
})
