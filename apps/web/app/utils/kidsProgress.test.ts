// @vitest-environment happy-dom
import { beforeEach, describe, expect, it } from 'vitest'
import { KIDS_ANSWERS, KIDS_CHAPTERS, KIDS_LESSON_SLUGS } from '#shared/kids'
import {
  KIDS_BADGES,
  KIDS_LABS,
  clearKidsProgress,
  completeKidsLab,
  kidsEarnedBadges,
  kidsLevel,
  kidsPoints,
  readKidsProgress,
  saveKidsProgress,
  submitKidsExam,
  type KidsProgress
} from './kidsProgress'

const KEY = 'payvand:kids-progress'
const empty = (): KidsProgress => ({ lessons: {}, labs: [] })
const right = (slug: string) => [...KIDS_ANSWERS[slug]!]
const wrong = (slug: string) => right(slug).map((answer, index) => index === 1 ? (answer + 1) % 3 : answer)

describe('kids exams', () => {
  it('pays a perfect first try 15 and a later pass 10, once', () => {
    const slug = 'what-is-money'
    const perfect = submitKidsExam(empty(), slug, right(slug))
    expect(perfect).toMatchObject({ passed: true, points: 15, badges: [`lesson-${slug}`] })

    const missed = submitKidsExam(empty(), slug, wrong(slug))
    expect(missed).toMatchObject({ passed: false, correct: [true, false, true], points: 0, badges: [] })
    const retry = submitKidsExam(missed.progress, slug, right(slug))
    expect(retry).toMatchObject({ passed: true, points: 10 })

    for (const answers of [right(slug), wrong(slug)]) {
      const again = submitKidsExam(retry.progress, slug, answers)
      expect(again).toMatchObject({ points: 0, badges: [] })
      expect(again.progress).toEqual(retry.progress)
    }
  })

  it('never passes an unanswered question or an unknown lesson', () => {
    expect(submitKidsExam(empty(), 'what-is-money', []).passed).toBe(false)
    expect(submitKidsExam(empty(), 'what-is-money', [0, null, 2]).passed).toBe(false)
    expect(() => submitKidsExam(empty(), 'nope', [0, 0, 0])).toThrow()
  })

  it('gives the chapter badge with its last lesson', () => {
    const [chapter] = KIDS_CHAPTERS
    let progress = empty()
    const earned = chapter!.lessons.map((slug) => {
      const result = submitKidsExam(progress, slug, right(slug))
      progress = result.progress
      return result
    })
    expect(earned.slice(0, -1).every(result => result.badges.length === 1)).toBe(true)
    expect(earned.at(-1)).toMatchObject({ points: 20 })
    expect(earned.at(-1)!.badges).toContain('chapter-money-and-blockchains')
  })

  it('gives one dedicated badge for every practice step', () => {
    let progress = empty()
    for (const lab of KIDS_LABS) {
      const result = completeKidsLab(progress, lab)
      expect(result.badges).toEqual([`lab-${lab}`])
      expect(result.points).toBe(15)
      progress = result.progress
    }
  })

  it('reaches every badge, 445 points and the top level by finishing everything', () => {
    let progress = empty()
    for (const slug of KIDS_LESSON_SLUGS) progress = submitKidsExam(progress, slug, right(slug)).progress
    for (const lab of KIDS_LABS) progress = completeKidsLab(progress, lab).progress
    expect(completeKidsLab(progress, 'pick-validator').points).toBe(0)
    expect(kidsEarnedBadges(progress)).toEqual(KIDS_BADGES)
    expect(KIDS_BADGES).toHaveLength(33)
    expect(kidsPoints(progress)).toBe(445)
    expect(kidsLevel(445)).toMatchObject({ level: { key: 'solana-star' }, next: null })
  })

  it('changes level at the exact threshold', () => {
    const keys = [0, 49, 50, 149, 150, 299, 300].map(points => kidsLevel(points).level.key)
    expect(keys).toEqual(['newcomer', 'newcomer', 'explorer', 'explorer', 'builder', 'builder', 'solana-star'])
    expect(kidsLevel(0).next?.key).toBe('explorer')
  })
})

describe('saved kids progress', () => {
  beforeEach(() => localStorage.clear())

  it('survives a reload and is gone after clearing', () => {
    const { progress } = submitKidsExam(empty(), 'what-is-money', right('what-is-money'))
    saveKidsProgress(progress)
    expect(readKidsProgress()).toEqual(progress)
    clearKidsProgress()
    expect(localStorage.getItem(KEY)).toBeNull()
    expect(readKidsProgress()).toEqual(empty())
  })

  it('drops what it does not know', () => {
    localStorage.setItem(KEY, JSON.stringify({
      lessons: { 'what-is-money': 'passed', 'what-is-crypto': 'gold', 'nope': 'passed' },
      labs: ['pick-validator', 'nope']
    }))
    expect(readKidsProgress()).toEqual({ lessons: { 'what-is-money': 'passed' }, labs: ['pick-validator'] })
    for (const broken of ['{', '[]', '{"lessons":null,"labs":3}']) {
      localStorage.setItem(KEY, broken)
      expect(readKidsProgress()).toEqual(empty())
    }
  })
})
