/**
 * Markdown content negotiation, before any page renders.
 *
 * A request that names `text/markdown` gets the page's Markdown document for the
 * routes that have one; every other request falls through to the page exactly as
 * before. `Vary: Accept` goes on every response, because the same URL answers
 * with two different representations and a cache that ignored the header would
 * hand one to a reader of the other.
 */
export default defineEventHandler((event) => {
  const method = event.method
  if (method !== 'GET' && method !== 'HEAD') return

  setResponseHeader(event, 'vary', 'Accept')

  if (!wantsMarkdown(getRequestHeader(event, 'accept'))) return

  const document = documentFor(getRequestURL(event).pathname)
  if (!document) return

  setResponseHeader(event, 'content-type', 'text/markdown; charset=utf-8')
  return document
})
