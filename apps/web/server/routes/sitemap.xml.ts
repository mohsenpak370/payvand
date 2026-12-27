import { readdirSync } from 'node:fs'
import { LEARN_LOCALES, learnGuidePath } from '#shared/learn'

/**
 * `/sitemap.xml`, prerendered at build time so the deployment serves it as a
 * file and the guide list can be read from disk while the build is running.
 */
export default defineEventHandler((event) => {
  const { siteUrl } = useRuntimeConfig().public

  setResponseHeader(event, 'content-type', 'application/xml; charset=utf-8')
  return sitemapXml(
    String(siteUrl ?? '').replace(/\/+$/, ''),
    sitemapEntries(sitemapDate(), guidePaths())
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
