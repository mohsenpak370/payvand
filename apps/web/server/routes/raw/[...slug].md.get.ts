import { existsSync, readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { LearnLocale } from '#shared/learn'
import { isLocalizedLearnLocale } from '#shared/learn'
import { blogIndexPath, blogMarkdownPath, blogPostPath } from '#shared/blog'
import {
  parseBlogMarkdown,
  renderBlogIndexMarkdown,
  renderBlogPostMarkdown
} from '../../utils/blogMarkdown'

/**
 * Raw Markdown copies of the blog index and every post, for readers and LLMs
 * that ask for Markdown rather than HTML. The blog pages are prerendered, so
 * these routes are prerendered too and no content database is needed per
 * request. The paths mirror the HTML pages:
 *
 *   /raw/blog.md and /raw/<lang>/blog.md
 *   /raw/blog/<slug>.md and /raw/<lang>/blog/<slug>.md
 */
export default defineEventHandler((event) => {
  const { siteUrl } = useRuntimeConfig().public
  const origin = String(siteUrl ?? '').replace(/\/+$/, '')
  const path = getRequestURL(event).pathname
    .replace(/^\/raw\//, '')
    .replace(/\.md$/, '')
    .replace(/^\/+|\/+$/g, '')
  const parts = path.split('/').filter(Boolean)

  let locale: LearnLocale = 'en'
  let postSlug: string | undefined

  if (parts[0] === 'blog') {
    if (parts.length > 2) throw notFound()
    postSlug = parts[1]
  } else if (isLocalizedLearnLocale(parts[0]) && parts[1] === 'blog') {
    locale = parts[0]
    if (parts.length > 3) throw notFound()
    postSlug = parts[2]
  } else {
    throw notFound()
  }

  if (postSlug !== undefined && !/^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(postSlug)) {
    throw notFound()
  }

  if (postSlug) {
    const file = join(process.cwd(), 'content', locale, 'blog', `${postSlug}.md`)
    if (!existsSync(file)) throw notFound()
    setResponseHeader(event, 'content-type', 'text/markdown; charset=utf-8')
    const post = parseBlogMarkdown(readFileSync(file, 'utf8'))
    return renderBlogPostMarkdown({
      ...post,
      canonicalUrl: `${origin}${blogPostPath(locale, postSlug)}`,
      markdownUrl: `${origin}${blogMarkdownPath(locale, postSlug)}`
    })
  }

  setResponseHeader(event, 'content-type', 'text/markdown; charset=utf-8')
  const copy = blogIndexCopy(locale)
  const posts = listBlogPosts(locale).map(post => ({
    ...post,
    url: `${origin}${blogPostPath(locale, post.slug)}`,
    markdownUrl: `${origin}${blogMarkdownPath(locale, post.slug)}`
  }))

  return renderBlogIndexMarkdown({
    ...copy,
    url: `${origin}${blogIndexPath(locale)}`,
    markdownUrl: `${origin}${blogMarkdownPath(locale)}`,
    posts
  })
})

function notFound() {
  return createError({ statusCode: 404, statusMessage: 'Page not found', fatal: true })
}

function blogIndexCopy(locale: LearnLocale): { title: string, description: string } {
  try {
    const file = join(process.cwd(), 'i18n', 'locales', `${locale}.json`)
    const data = JSON.parse(readFileSync(file, 'utf8')) as {
      blog?: { metaTitle?: string, metaDescription?: string }
    }
    return {
      title: data.blog?.metaTitle ?? 'Blog',
      description: data.blog?.metaDescription ?? ''
    }
  } catch {
    return { title: 'Blog', description: '' }
  }
}

function listBlogPosts(locale: LearnLocale) {
  const directory = join(process.cwd(), 'content', locale, 'blog')
  let files: string[]
  try {
    files = readdirSync(directory).filter(file => file.endsWith('.md'))
  } catch {
    return []
  }

  return files
    .map((file) => {
      const slug = file.replace(/\.md$/, '')
      const post = parseBlogMarkdown(readFileSync(join(directory, file), 'utf8'))
      return { slug, ...post }
    })
    .sort((a, b) => b.publishedAt.localeCompare(a.publishedAt) || a.slug.localeCompare(b.slug))
}
