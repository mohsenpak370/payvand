import { readdirSync } from 'node:fs'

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
 * Every guide, from the markdown files the content module compiles. A build
 * without the directory (a preview that only bundles the server) still answers,
 * with the fixed pages alone.
 */
function guidePaths(): string[] {
  try {
    return readdirSync('content/en/learn')
      .filter(file => file.endsWith('.md'))
      .map(file => `/learn/${file.replace(/\.md$/, '')}`)
  } catch {
    return []
  }
}
