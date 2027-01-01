import { computed, ref } from 'vue'
import { clearKidsProfile, readKidsProfile, saveKidsProfile, type KidsProfile } from '~/utils/kidsProfile'
import {
  clearKidsProgress,
  completeKidsLabs,
  kidsLevel,
  kidsPoints,
  readKidsProgress,
  saveKidsProgress,
  submitKidsExam,
  type KidsExamResult,
  type KidsLab,
  type KidsLevel,
  type KidsProgress
} from '~/utils/kidsProgress'
import { clearKidsWallet } from '~/utils/kidsWallet'

/** What the child just earned, for the one dialog that celebrates it. */
export interface KidsReward {
  points: number
  badges: string[]
  /** The new level, when these points reached one. */
  level: KidsLevel | null
}

// Shared by the kids layout and its pages. Every /kids route is client-only, so
// these are one child's, never a server's.
const profile = ref<KidsProfile | null>(null)
const progress = ref<KidsProgress>({ lessons: {}, labs: [] })
const reward = ref<KidsReward | null>(null)
const exitAsked = ref(false)

const points = computed(() => kidsPoints(progress.value))
const level = computed(() => kidsLevel(points.value))

function load(): void {
  profile.value = readKidsProfile()
  progress.value = readKidsProgress()
  reward.value = null
  exitAsked.value = false
}

function start(next: KidsProfile): void {
  saveKidsProfile(next)
  profile.value = next
}

function keep(earned: Pick<KidsExamResult, 'progress' | 'points' | 'badges'>, before: KidsProgress): void {
  saveKidsProgress(earned.progress)
  progress.value = earned.progress
  if (!earned.badges.length) return
  const reached = kidsLevel(kidsPoints(earned.progress)).level
  const had = kidsLevel(kidsPoints(before)).level
  reward.value = {
    points: earned.points,
    badges: earned.badges,
    level: reached.key === had.key ? null : reached
  }
}

// Both start from what is stored, not from this page's copy: another tab may
// have earned something since.
function submitExam(slug: string, chosen: readonly (number | null)[]): KidsExamResult {
  const before = readKidsProgress()
  const result = submitKidsExam(before, slug, chosen)
  keep(result, before)
  return result
}

/** A check that ends after "Exit kids mode" must not write progress back. */
function completeLab(...labs: KidsLab[]): void {
  if (!profile.value || !labs.length) return
  const before = readKidsProgress()
  keep(completeKidsLabs(before, labs), before)
}

/**
 * "Exit kids mode". The key goes first: if the browser refuses, this throws
 * with everything else still in place, and the child can try again.
 */
async function exit(): Promise<void> {
  await clearKidsWallet()
  clearKidsProfile()
  clearKidsProgress()
  load()
}

export function useKidsMode() {
  return { profile, progress, reward, exitAsked, points, level, load, start, submitExam, completeLab, exit }
}
