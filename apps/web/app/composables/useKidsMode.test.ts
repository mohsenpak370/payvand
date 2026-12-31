// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { KIDS_ANSWERS, KIDS_LESSON_SLUGS } from '#shared/kids'
import { fakeKeyStore } from '~/test-utils/fakeKeyStore'
import { kidsAirdropReceived, markKidsAirdropReceived } from '~/utils/kidsProfile'
import { kidsNextLesson, readKidsProgress, saveKidsProgress } from '~/utils/kidsProgress'
import { useKidsMode } from './useKidsMode'

const kids = useKidsMode()
const reward = () => kids.reward.value
let store: ReturnType<typeof fakeKeyStore>

beforeEach(() => {
  localStorage.clear()
  store = fakeKeyStore()
  vi.stubGlobal('indexedDB', store.factory)
  kids.load()
})
afterEach(() => vi.unstubAllGlobals())

describe('kids mode', () => {
  it('celebrates a first pass once, with the new level when there is one', () => {
    const pass = (slug: string) => kids.submitExam(slug, KIDS_ANSWERS[slug]!)
    pass('what-is-money')
    expect(kids.reward.value).toEqual({ points: 15, badges: ['lesson-what-is-money'], level: null })
    kids.reward.value = null
    pass('what-is-money')
    expect(kids.reward.value).toBeNull()
    pass('what-is-a-blockchain')
    pass('what-is-crypto')
    pass('what-is-solana')
    expect(reward()?.badges).toEqual(['lesson-what-is-solana', 'chapter-money-and-blockchains'])
    expect(reward()?.level?.key).toBe('explorer')
    expect(kids.points.value).toBe(65)
    expect(kidsNextLesson(kids.progress.value)).toBe(KIDS_LESSON_SLUGS[4])
  })

  it('keeps what another tab earned in the meantime', () => {
    kids.start({ nickname: 'Sam', currency: 'usdc' })
    saveKidsProgress({ lessons: { 'what-is-money': 'passed' }, labs: [] })
    kids.completeLab('wallet-ready')
    expect(readKidsProgress()).toEqual({ lessons: { 'what-is-money': 'passed' }, labs: ['wallet-ready'] })
  })

  it('deletes the key, nickname and progress on exit, and keeps the airdrop mark', async () => {
    kids.start({ nickname: 'Sam', currency: 'usdc' })
    kids.completeLab('wallet-ready')
    markKidsAirdropReceived()
    await kids.exit()
    // A balance check that was still running when the child left.
    kids.completeLab('wallet-ready')
    expect(kids.profile.value).toBeNull()
    expect(kids.points.value).toBe(0)
    expect(Object.keys(localStorage)).toEqual(['payvand:kids-airdrop'])
    expect(kidsAirdropReceived()).toBe(true)
  })

  it('deletes nothing when the key cannot be deleted', async () => {
    kids.start({ nickname: 'Sam', currency: 'usdc' })
    store.state.broken = true
    await expect(kids.exit()).rejects.toThrow()
    kids.load()
    expect(kids.profile.value?.nickname).toBe('Sam')
  })
})
