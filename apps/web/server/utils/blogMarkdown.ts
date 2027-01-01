export interface BlogMarkdownPost {
  title: string
  description: string
  publishedAt: string
  updatedAt: string
  body: string
}

/**
 * Read the small YAML frontmatter block every blog post carries, and return
 * the body without it. The frontmatter only holds scalar strings, so a line
 * reader is enough and keeps the server bundle free of a parser dependency.
 */
export function parseBlogMarkdown(source: string): BlogMarkdownPost {
  const match = /^---\r?\n([\s\S]*?)\r?\n---\r?\n?/.exec(source)
  if (!match) {
    return { title: '', description: '', publishedAt: '', updatedAt: '', body: source.trim() }
  }

  const data: Record<string, string> = {}
  for (const line of match[1]!.split(/\r?\n/)) {
    const separator = line.indexOf(':')
    if (separator <= 0) continue
    const key = line.slice(0, separator).trim()
    let value = line.slice(separator + 1).trim()
    if (
      (value.startsWith('"') && value.endsWith('"'))
      || (value.startsWith('\'') && value.endsWith('\''))
    ) {
      value = value.slice(1, -1)
    }
    data[key] = value
  }

  return {
    title: data.title ?? '',
    description: data.description ?? '',
    publishedAt: data.publishedAt ?? '',
    updatedAt: data.updatedAt ?? data.publishedAt ?? '',
    body: source.slice(match[0].length).trim()
  }
}

/** One blog post as a Markdown document for an LLM or a reader without HTML. */
export function renderBlogPostMarkdown(
  post: BlogMarkdownPost & { canonicalUrl: string, markdownUrl: string }
): string {
  const parts = [
    `# ${post.title}`,
    `> ${post.description}`,
    `Published: ${post.publishedAt}`,
    ...(post.updatedAt && post.updatedAt !== post.publishedAt ? [`Updated: ${post.updatedAt}`] : []),
    `Canonical: ${post.canonicalUrl}`,
    `Markdown: ${post.markdownUrl}`,
    post.body
  ]
  return `${parts.join('\n\n')}\n`
}

/** A blog index as a Markdown document listing every post in the language. */
export function renderBlogIndexMarkdown(
  index: {
    title: string
    description: string
    url: string
    markdownUrl: string
    posts: (BlogMarkdownPost & { url: string, markdownUrl: string })[]
  }
): string {
  const parts = [
    `# ${index.title}`,
    `> ${index.description}`,
    `Index: ${index.url}`,
    `Markdown: ${index.markdownUrl}`,
    `Posts: ${index.posts.length}`
  ]

  for (const post of index.posts) {
    parts.push(
      `## [${post.title}](${post.url})`,
      post.description,
      `Published: ${post.publishedAt}${post.updatedAt && post.updatedAt !== post.publishedAt ? ` · Updated: ${post.updatedAt}` : ''}`,
      `Read: ${post.url} · Markdown: ${post.markdownUrl}`
    )
  }

  return `${parts.join('\n\n')}\n`
}
