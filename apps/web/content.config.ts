import { defineCollection, defineContentConfig, z } from '@nuxt/content'

// One collection for the plain-language guides under /learn. `category` splits
// the index into its groups — the ideas, Solana itself, the app, and staying
// safe — and `order` is the reading order inside each group, so the index
// never depends on filenames.
//
// The guides sit under `content/<locale>/learn/` because the folder is the
// locale: the set of files is what a reader of that language gets. `prefix`
// hides the folder from the URL, so a guide is still /learn/<slug> in every
// language; the pages pick the collection that matches the current locale.
// Date-only values (YYYY-MM-DD) so the article's dates do not depend on the
// build machine's time zone.
const guideDate = z.string().regex(/^\d{4}-\d{2}-\d{2}$/)

const learnSchema = z.object({
  title: z.string(),
  description: z.string(),
  category: z.enum(['basics', 'solana', 'payvand', 'safety', 'technical']),
  order: z.number(),
  // Technical guides assume some familiarity with keys and transactions,
  // and are labelled as such wherever they appear.
  level: z.enum(['beginner', 'technical']).optional(),
  publishedAt: guideDate,
  updatedAt: guideDate
})

const blogSchema = z.object({
  title: z.string(),
  description: z.string(),
  publishedAt: guideDate,
  updatedAt: guideDate
})

const blogCollection = (locale: string) => defineCollection({
  type: 'page',
  source: {
    include: `${locale}/blog/*.md`,
    prefix: '/blog'
  },
  schema: blogSchema
})

// Plan 0035: kids lessons. The text, word box and exam questions are localized;
// the answer keys are in `shared/kids.ts`, once for every language.
const kidsSchema = z.object({
  title: z.string(),
  description: z.string(),
  chapter: z.number().min(1).max(5),
  order: z.number().min(1),
  emoji: z.string(),
  words: z.array(z.object({
    term: z.string(),
    meaning: z.string()
  })),
  questions: z.array(z.object({
    id: z.string(),
    prompt: z.string(),
    choices: z.array(z.string()).length(3)
  }))
})

const kidsCollection = (locale: string) => defineCollection({
  type: 'page',
  source: {
    include: `${locale}/kids/*.md`,
    prefix: '/kids/learn'
  },
  schema: kidsSchema
})

export default defineContentConfig({
  collections: {
    kids: kidsCollection('en'),
    kidsFa: kidsCollection('fa'),
    kidsFr: kidsCollection('fr'),
    kidsDe: kidsCollection('de'),
    kidsEs: kidsCollection('es'),
    kidsJa: kidsCollection('ja'),
    kidsKo: kidsCollection('ko'),
    learn: defineCollection({
      type: 'page',
      source: {
        include: 'en/learn/*.md',
        prefix: '/learn'
      },
      schema: learnSchema
    }),
    blog: blogCollection('en'),
    blogFa: blogCollection('fa'),
    blogFr: blogCollection('fr'),
    blogDe: blogCollection('de'),
    blogEs: blogCollection('es'),
    blogJa: blogCollection('ja'),
    blogKo: blogCollection('ko'),
    learnFa: defineCollection({
      type: 'page',
      source: {
        include: 'fa/learn/*.md',
        prefix: '/learn'
      },
      schema: learnSchema
    }),
    learnFr: defineCollection({
      type: 'page',
      source: {
        include: 'fr/learn/*.md',
        prefix: '/learn'
      },
      schema: learnSchema
    }),
    learnDe: defineCollection({
      type: 'page',
      source: {
        include: 'de/learn/*.md',
        prefix: '/learn'
      },
      schema: learnSchema
    }),
    learnEs: defineCollection({
      type: 'page',
      source: {
        include: 'es/learn/*.md',
        prefix: '/learn'
      },
      schema: learnSchema
    }),
    learnJa: defineCollection({
      type: 'page',
      source: {
        include: 'ja/learn/*.md',
        prefix: '/learn'
      },
      schema: learnSchema
    }),
    learnKo: defineCollection({
      type: 'page',
      source: {
        include: 'ko/learn/*.md',
        prefix: '/learn'
      },
      schema: learnSchema
    })
  }
})
