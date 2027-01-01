/**
 * Routes and content facts for the kids learning area (`/kids`). Every kid link
 * stays under `/kids`; the locale only changes which content collection is
 * read, not the address. Points, badges and grading are in
 * `app/utils/kidsProgress.ts`.
 */

export type KidsLocale = 'en' | 'fa' | 'fr' | 'de' | 'es' | 'ja' | 'ko'

export const KIDS_LOCALES: readonly KidsLocale[] = ['en', 'fa', 'fr', 'de', 'es', 'ja', 'ko']

/**
 * The stablecoins a child can pick. One is picked with the nickname, and that is
 * the only coin the child is given, asks for and pays with.
 */
export const KIDS_CURRENCIES = ['usdc', 'eurc'] as const
export type KidsCurrency = typeof KIDS_CURRENCIES[number]

/** The Nuxt Content collection holding each language's kids lessons. */
export const KIDS_COLLECTIONS = {
  en: 'kids',
  fa: 'kidsFa',
  fr: 'kidsFr',
  de: 'kidsDe',
  es: 'kidsEs',
  ja: 'kidsJa',
  ko: 'kidsKo'
} as const satisfies Record<KidsLocale, string>

export interface KidsChapter {
  number: number
  key: string
  emoji: string
  lessons: readonly string[]
}

export const KIDS_CHAPTERS: readonly KidsChapter[] = [
  {
    number: 1,
    key: 'money-and-blockchains',
    emoji: '💰',
    lessons: ['what-is-money', 'what-is-a-blockchain', 'what-is-crypto', 'what-is-solana']
  },
  {
    number: 2,
    key: 'wallets-and-keys',
    emoji: '🔑',
    lessons: ['what-is-a-wallet', 'public-and-private-keys', 'your-seed-phrase-is-a-secret']
  },
  {
    number: 3,
    key: 'payments-on-solana',
    emoji: '💸',
    lessons: ['accounts-and-transactions', 'what-is-a-fee', 'sending-and-receiving', 'stablecoins', 'payment-codes-and-receipts']
  },
  {
    number: 4,
    key: 'how-solana-works',
    emoji: '⚙️',
    lessons: ['blocks-slots-and-epochs', 'what-is-a-validator', 'proof-of-stake', 'staking-and-delegation', 'when-is-a-payment-final']
  },
  {
    number: 5,
    key: 'safety-and-good-habits',
    emoji: '🛡️',
    lessons: ['spotting-scams', 'check-before-you-sign', 'lost-device-and-closing-accounts']
  }
]

export const KIDS_LESSON_SLUGS: readonly string[] = KIDS_CHAPTERS.flatMap(chapter => chapter.lessons)

/**
 * The right choice of each question, `<slug>-q1` to `-q3`, counted from zero.
 * They are here once because every language lists its choices in the same order.
 * A child could look them up: a kid badge is worth nothing to anyone else.
 */
export const KIDS_ANSWERS: Readonly<Record<string, readonly number[]>> = {
  'what-is-money': [0, 1, 2],
  'what-is-a-blockchain': [1, 0, 2],
  'what-is-crypto': [0, 2, 1],
  'what-is-solana': [2, 0, 1],
  'what-is-a-wallet': [1, 2, 0],
  'public-and-private-keys': [0, 1, 2],
  'your-seed-phrase-is-a-secret': [2, 1, 0],
  'accounts-and-transactions': [1, 0, 2],
  'what-is-a-fee': [0, 2, 1],
  'sending-and-receiving': [1, 2, 0],
  'stablecoins': [2, 1, 0],
  'payment-codes-and-receipts': [0, 2, 1],
  'blocks-slots-and-epochs': [1, 0, 2],
  'what-is-a-validator': [2, 1, 0],
  'proof-of-stake': [0, 2, 1],
  'staking-and-delegation': [1, 0, 2],
  'when-is-a-payment-final': [2, 1, 0],
  'spotting-scams': [0, 1, 2],
  'check-before-you-sign': [1, 2, 0],
  'lost-device-and-closing-accounts': [2, 0, 1]
}

export function isKidsLocale(value: unknown): value is KidsLocale {
  return typeof value === 'string' && KIDS_LOCALES.includes(value as KidsLocale)
}

export function kidsHomePath(): string {
  return '/kids'
}

export function kidsLearnPath(): string {
  return '/kids/learn'
}

export function kidsLessonPath(slug: string): string {
  return `/kids/learn/${slug}`
}

export function kidsPracticePath(): string {
  return '/kids/practice'
}

export function kidsStakePath(): string {
  return '/kids/practice/stake'
}

export function kidsBadgesPath(): string {
  return '/kids/badges'
}

/**
 * The English search and social copy for `/kids`. The seven locales carry the
 * same text in `kids.meta`; the server plugin needs the English pair because a
 * crawler reads the raw HTML of a client-only route before any locale is set.
 */
export const KIDS_META_TITLE = 'Payvand Kids — Learn about money, wallets and Solana'
export const KIDS_META_DESCRIPTION
  = 'A free, playful place for children to learn how money, wallets and blockchains work, and to practise with test money. No account needed.'
export const KIDS_OG_IMAGE_PATH = '/og/kids.png'

export function kidsParentsPath(): string {
  return '/kids/parents'
}

/** True for the kids home or any page under it, ignoring query and hash. */
export function isKidsPath(path: string): boolean {
  const clean = path.split(/[?#]/, 1)[0] ?? ''
  return clean === '/kids' || clean.startsWith('/kids/')
}

/** The chapter a lesson slug belongs to, or `undefined` for an unknown slug. */
export function kidsChapterFor(slug: string): KidsChapter | undefined {
  return KIDS_CHAPTERS.find(chapter => chapter.lessons.includes(slug))
}
