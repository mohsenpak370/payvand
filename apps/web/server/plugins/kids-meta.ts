/**
 * Search and social meta for `/kids`, for the crawlers that do not run its
 * JavaScript. `/kids` is client-only (nuxt.config routeRules), so its head is
 * not rendered on the server; this adds the same title, description, canonical
 * and social card that `app.vue` sets in the browser.
 */
import { KIDS_META_DESCRIPTION, KIDS_META_TITLE, KIDS_OG_IMAGE_PATH, isKidsPath } from '#shared/kids'
import { canonicalPath } from '#shared/site'

function escapeAttr(value: string): string {
  return value
    .replace(/&/g, '&amp;')
    .replace(/"/g, '&quot;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
}

export default defineNitroPlugin((nitroApp) => {
  nitroApp.hooks.hook('render:html', (html, { event }) => {
    const path = getRequestURL(event).pathname
    if (!isKidsPath(path)) return

    const siteUrl = String(useRuntimeConfig(event).public.siteUrl ?? '').replace(/\/+$/, '')
    const canonical = `${siteUrl}${canonicalPath(path)}`
    const image = `${siteUrl}${KIDS_OG_IMAGE_PATH}`
    const title = escapeAttr(KIDS_META_TITLE)
    const description = escapeAttr(KIDS_META_DESCRIPTION)

    html.head.push(`
      <title>${title}</title>
      <meta name="description" content="${description}">
      <link rel="canonical" href="${escapeAttr(canonical)}">
      <meta property="og:type" content="website">
      <meta property="og:site_name" content="Payvand">
      <meta property="og:title" content="${title}">
      <meta property="og:description" content="${description}">
      <meta property="og:url" content="${escapeAttr(canonical)}">
      <meta property="og:image" content="${escapeAttr(image)}">
      <meta property="og:image:alt" content="${description}">
      <meta property="og:image:width" content="1200">
      <meta property="og:image:height" content="630">
      <meta property="og:image:type" content="image/png">
      <meta name="twitter:card" content="summary_large_image">
      <meta name="twitter:title" content="${title}">
      <meta name="twitter:description" content="${description}">
      <meta name="twitter:image" content="${escapeAttr(image)}">
    `)
  })
})
