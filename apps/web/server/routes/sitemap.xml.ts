import { readdirSync, readFileSync } from 'node:fs'
import { LEARN_LOCALES, learnGuidePath } from '#shared/learn'
import { blogPostPath } from '#shared/blog'
import type { SitemapPost } from '../utils/sitemap'

/**
 * `/sitemap.xml`, prerendered at build time so the deployment serves it as a
 * file and the guide list can be read from disk while the build is running.
 */
export default defineEventHandler((event) => {
  const { siteUrl } = useRuntimeConfig().public

  setResponseHeader(event, 'content-type', 'application/xml; charset=utf-8')
  return sitemapXml(
    String(siteUrl ?? '').replace(/\/+$/, ''),
    sitemapEntries(sitemapDate(), guidePaths(), blogPaths())
  )
})

/**
 * Every guide in every language, from the markdown files the content module
 * compiles. A build without the directories (a preview that only bundles the
 * server) still answers, with the fixed pages alone.
 */
function guidePaths(): string[] {
  const paths: string[] = []
  for (const { code } of LEARN_LOCALES) {
    try {
      for (const file of readdirSync(`content/${code}/learn`)) {
        if (!file.endsWith('.md')) continue
        paths.push(learnGuidePath(code, file.replace(/\.md$/, '')))
      }
    } catch {
      // A language whose markdown is missing still has its index entry.
    }
  }
  return paths
}

/**
 * Every blog post in every language, read from the markdown folders the content
 * module compiles. A new markdown file joins the sitemap on the next build with
 * no edit to this route or to a hand-kept list, and its lastmod comes from the
 * post's own updatedAt or publishedAt date.
 */
function blogPaths(): SitemapPost[] {
  const paths: SitemapPost[] = []
  for (const { code } of LEARN_LOCALES) {
    try {
      const directory = `content/${code}/blog`
      for (const file of readdirSync(directory)) {
        if (!file.endsWith('.md')) continue
        const source = readFileSync(`${directory}/${file}`, 'utf8')
        const lastmod = frontMatterDate(source)
        paths.push({
          path: blogPostPath(code, file.replace(/\.md$/, '')),
          ...(lastmod ? { lastmod } : {})
        })
      }
    } catch {
      // A language whose markdown is missing still has its index entry.
    }
  }
  return paths
}
