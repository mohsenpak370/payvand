// @vitest-environment happy-dom
import { ref } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import {
  clearKidsCircleFaucetOpened,
  clearKidsProfile,
  kidsAirdropReceived,
  kidsCircleFaucetOpened,
  markKidsCircleFaucetOpened,
  readKidsProfile,
  saveKidsProfile
} from '~/utils/kidsProfile'
import { useKidsAirdrop } from './useKidsAirdrop'

const fetchMock = vi.fn()

beforeEach(() => {
  localStorage.clear()
  fetchMock.mockReset().mockResolvedValue({ signature: 's' })
  vi.stubGlobal('$fetch', fetchMock)
  vi.stubGlobal('ref', ref)
  vi.stubGlobal('appT', (key: string) => key)
  vi.stubGlobal('useRuntimeConfig', () => ({ public: { apiBase: '' } }))
})
afterEach(() => vi.unstubAllGlobals())

describe('the kids airdrop', () => {
  it('asks for the picked coin without a session, once per device', async () => {
    const airdrop = useKidsAirdrop()
    expect(await airdrop.claim('W1', 'eurc')).toBe(true)
    expect(fetchMock).toHaveBeenCalledExactlyOnceWith('/api/faucet', {
      method: 'POST',
      body: { wallet: 'W1', currency: 'eurc' }
    })
    // Leaving kids mode and coming back with a new wallet does not start it over.
    clearKidsProfile()
    expect(await useKidsAirdrop().claim('W2', 'usdc')).toBe(false)
    expect(fetchMock).toHaveBeenCalledTimes(1)
  })

  it('sends one request for a double tap', async () => {
    const airdrop = useKidsAirdrop()
    await Promise.all([airdrop.claim('W1', 'usdc'), airdrop.claim('W1', 'usdc')])
    expect(fetchMock).toHaveBeenCalledTimes(1)
  })

  it('can be tried again after a failure', async () => {
    fetchMock.mockRejectedValueOnce(Object.assign(new Error('x'), { statusCode: 500 }))
    const airdrop = useKidsAirdrop()
    expect(await airdrop.claim('W1', 'usdc')).toBe(false)
    expect(airdrop.failure.value).toBe('kids.airdrop.error')
    expect(kidsAirdropReceived()).toBe(false)
    expect(await airdrop.claim('W1', 'usdc')).toBe(true)
    expect(airdrop.failure.value).toBe('')
  })

  it('tells the daily limit apart from asking too often, and marks neither', async () => {
    const refusal = (data: object) => Object.assign(new Error('x'), { statusCode: 429, data })
    const airdrop = useKidsAirdrop()
    fetchMock.mockRejectedValueOnce(refusal({ error: 'x', code: 'kids_daily_limit' }))
    await airdrop.claim('W1', 'usdc')
    expect(airdrop.failure.value).toBe('kids.airdrop.dailyLimit')
    fetchMock.mockRejectedValueOnce(refusal({ error: 'x' }))
    await airdrop.claim('W1', 'usdc')
    expect(airdrop.failure.value).toBe('kids.airdrop.tooMany')
    expect(kidsAirdropReceived()).toBe(false)
  })

  it('counts a wallet the API already paid as received', async () => {
    fetchMock.mockRejectedValueOnce(Object.assign(new Error('x'), { statusCode: 409 }))
    const airdrop = useKidsAirdrop()
    await airdrop.claim('W1', 'usdc')
    expect(airdrop.received.value).toBe(true)
    expect(airdrop.failure.value).toBe('')
  })
})

describe('the kids profile', () => {
  it('remembers the balance before a Circle faucet trip until it is cleared or the child exits', () => {
    expect(kidsCircleFaucetOpened()).toBeNull()
    markKidsCircleFaucetOpened(2_500_000)
    expect(kidsCircleFaucetOpened()).toBe(2_500_000)
    clearKidsCircleFaucetOpened()
    expect(kidsCircleFaucetOpened()).toBeNull()
    markKidsCircleFaucetOpened(0)
    clearKidsProfile()
    expect(kidsCircleFaucetOpened()).toBeNull()
  })

  it('needs a nickname and one of the two coins', () => {
    expect(readKidsProfile()).toBeNull()
    saveKidsProfile({ nickname: ' Sam ', currency: 'eurc' })
    expect(readKidsProfile()).toEqual({ nickname: 'Sam', currency: 'eurc' })
    for (const broken of [{ nickname: ' ', currency: 'usdc' }, { nickname: 'Sam', currency: 'sol' }, {}]) {
      localStorage.setItem('payvand:kids-profile', JSON.stringify(broken))
      expect(readKidsProfile()).toBeNull()
    }
  })
})
