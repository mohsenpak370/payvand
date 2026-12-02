/**
 * A 404 that an agent can read.
 *
 * Nuxt renders its "page not found" screen for an unknown path and sets the
 * status to 404; this hook sees the finished response and, when the request
 * asked for Markdown, swaps the HTML body for the Markdown one. The status stays
 * 404: the point is a readable explanation, not a page that pretends to exist.
 */
export default defineNitroPlugin((nitroApp) => {
  nitroApp.hooks.hook('render:response', (response, { event }) => {
    if (!wantsMarkdown(getRequestHeader(event, 'accept'))) return

    const status = response.statusCode ?? getResponseStatus(event)
    if (status !== 404) return

    response.statusCode = 404
    response.headers = {
      ...response.headers,
      'content-type': 'text/markdown; charset=utf-8',
      'vary': 'Accept'
    }
    response.body = notFoundMarkdown(getRequestURL(event).pathname)
  })
})
