import { KIDS_ANSWERS, KIDS_CHAPTERS, KIDS_LESSON_SLUGS } from '#shared/kids'
import { readStoredObject, writeStoredObject } from './persistedJson'

/**
 * A child's progress, kept on the device and nowhere else (plan 0035). Only what
 * happened is stored; points, level and badges are worked out from it, so a
 * repeat can never pay twice.
 */
const STORAGE_KEY = 'payvand:kids-progress'

/**
 * What a child can try. The first two are recorded once the page has seen them on
 * chain. `pick-validator` is a walkthrough with real validators and no coins: a
 * kids wallet holds no SOL, and devnet's smallest stake is 1 SOL.
 */
export const KIDS_LABS = [
  'wallet-ready',
  'airdrop-claimed',
  'faucet-used',
  'payment-created',
  'payment-received',
  'payment-paid',
  'first-payment',
  'pick-validator'
] as const
export type KidsLab = typeof KIDS_LABS[number]

export const KIDS_LAB_EMOJI: Readonly<Record<KidsLab, string>> = {
  'wallet-ready': '👛',
  'airdrop-claimed': '🎁',
  'faucet-used': '🚰',
  'payment-created': '🧾',
  'payment-received': '📥',
  'payment-paid': '💸',
  'first-payment': '🤝',
  'pick-validator': '🗳️'
}

const KIDS_EXAM_POINTS = 10
/** On top of the exam's points when the very first try is all correct. */
const KIDS_PERFECT_BONUS = 5
const KIDS_CHAPTER_POINTS = 5
const KIDS_LAB_POINTS = 15

const KIDS_LEVELS = [
  { key: 'newcomer', minPoints: 0 },
  { key: 'explorer', minPoints: 50 },
  { key: 'builder', minPoints: 150 },
  { key: 'solana-star', minPoints: 300 }
] as const
export type KidsLevel = typeof KIDS_LEVELS[number]

/** `tried` is an exam not passed yet; `perfect` was passed on the first try. */
export type KidsLessonState = 'tried' | 'passed' | 'perfect'

export interface KidsProgress {
  lessons: Record<string, KidsLessonState>
  labs: KidsLab[]
}

export interface KidsExamResult {
  progress: KidsProgress
  /** One flag per question, in order. */
  correct: boolean[]
  /** Every question has to be right. */
  passed: boolean
  /** Points and badges this submit earned; none after the first pass. */
  points: number
  badges: string[]
}

/** Every kid badge, in display order. */
export const KIDS_BADGES: readonly string[] = [
  ...KIDS_LESSON_SLUGS.map(slug => `lesson-${slug}`),
  ...KIDS_CHAPTERS.map(chapter => `chapter-${chapter.key}`),
  ...KIDS_LABS.map(lab => `lab-${lab}`)
]

export function kidsLessonPassed(progress: KidsProgress, slug: string): boolean {
  const state = progress.lessons[slug]
  return state === 'passed' || state === 'perfect'
}

/** The first lesson not passed yet, or null when all are. */
export function kidsNextLesson(progress: KidsProgress): string | null {
  return KIDS_LESSON_SLUGS.find(slug => !kidsLessonPassed(progress, slug)) ?? null
}

export function kidsEarnedBadges(progress: KidsProgress): string[] {
  return [
    ...KIDS_LESSON_SLUGS.filter(slug => kidsLessonPassed(progress, slug)).map(slug => `lesson-${slug}`),
    ...KIDS_CHAPTERS
      .filter(chapter => chapter.lessons.every(slug => kidsLessonPassed(progress, slug)))
      .map(chapter => `chapter-${chapter.key}`),
    ...KIDS_LABS.filter(lab => progress.labs.includes(lab)).map(lab => `lab-${lab}`)
  ]
}

export function kidsPoints(progress: KidsProgress): number {
  const perfect = KIDS_LESSON_SLUGS.filter(slug => progress.lessons[slug] === 'perfect').length
  return kidsEarnedBadges(progress).reduce((total, badge) => {
    if (badge.startsWith('lesson-')) return total + KIDS_EXAM_POINTS
    return total + (badge.startsWith('chapter-') ? KIDS_CHAPTER_POINTS : KIDS_LAB_POINTS)
  }, perfect * KIDS_PERFECT_BONUS)
}

/** The level a total reaches, and the one after it unless this is the last. */
export function kidsLevel(points: number): { level: KidsLevel, next: KidsLevel | null } {
  const index = Math.max(0, KIDS_LEVELS.findLastIndex(level => points >= level.minPoints))
  return { level: KIDS_LEVELS[index]!, next: KIDS_LEVELS[index + 1] ?? null }
}

/** Grades one exam. A retake after a pass is graded but changes nothing. */
export function submitKidsExam(
  progress: KidsProgress,
  slug: string,
  chosen: readonly (number | null)[]
): KidsExamResult {
  const answers = KIDS_ANSWERS[slug]
  if (!answers) throw new Error(`Unknown kids lesson: ${slug}`)
  const correct = answers.map((answer, index) => chosen[index] === answer)
  const passed = correct.every(Boolean)
  if (kidsLessonPassed(progress, slug)) {
    return { progress, correct, passed, points: 0, badges: [] }
  }
  const state = passed ? (progress.lessons[slug] ? 'passed' : 'perfect') : 'tried'
  return {
    correct,
    passed,
    ...earned(progress, { ...progress, lessons: { ...progress.lessons, [slug]: state } })
  }
}

export function completeKidsLabs(
  progress: KidsProgress,
  labs: readonly KidsLab[]
): Pick<KidsExamResult, 'progress' | 'points' | 'badges'> {
  const fresh = labs.filter((lab, index) => !progress.labs.includes(lab) && labs.indexOf(lab) === index)
  if (!fresh.length) return { progress, points: 0, badges: [] }
  return earned(progress, { ...progress, labs: [...progress.labs, ...fresh] })
}

export function completeKidsLab(
  progress: KidsProgress,
  lab: KidsLab
): Pick<KidsExamResult, 'progress' | 'points' | 'badges'> {
  return completeKidsLabs(progress, [lab])
}

function earned(before: KidsProgress, progress: KidsProgress) {
  const had = kidsEarnedBadges(before)
  return {
    progress,
    points: kidsPoints(progress) - kidsPoints(before),
    badges: kidsEarnedBadges(progress).filter(badge => !had.includes(badge))
  }
}

/** The saved progress, without anything this build does not know. */
export function readKidsProgress(): KidsProgress {
  const stored = readStoredObject(STORAGE_KEY)
  const lessons = (stored?.lessons ?? {}) as Record<string, unknown>
  const labs = Array.isArray(stored?.labs) ? stored.labs : []
  const progress: KidsProgress = { lessons: {}, labs: KIDS_LABS.filter(lab => labs.includes(lab)) }
  for (const slug of KIDS_LESSON_SLUGS) {
    const state = lessons[slug]
    if (state === 'tried' || state === 'passed' || state === 'perfect') progress.lessons[slug] = state
  }
  return progress
}

export function saveKidsProgress(progress: KidsProgress): void {
  writeStoredObject(STORAGE_KEY, { ...progress })
}

/** Part of "Exit kids mode". */
export function clearKidsProgress(): void {
  writeStoredObject(STORAGE_KEY, null)
}
