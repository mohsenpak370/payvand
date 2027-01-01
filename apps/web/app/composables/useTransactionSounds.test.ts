// @vitest-environment happy-dom
import { flushPromises } from '@vue/test-utils'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { getCurrentScope, onScopeDispose, ref } from 'vue'

/** A card's sound plays with its card, or never. */

const start = vi.fn()
let state: AudioContextState
let resume: () => Promise<void>

beforeEach(() => {
  vi.resetModules()
  start.mockClear()
  state = 'running'
  resume = async () => {}
  class FakeContext {
    destination = {}
    get state() {
      return state
    }

    resume = () => resume()
    decodeAudioData = async () => ({})
    createGain = () => ({ gain: { value: 1 }, connect: () => {} })
    createBufferSource = () => ({ buffer: null, connect: () => {}, start })
  }
  vi.stubGlobal('AudioContext', FakeContext)
  vi.stubGlobal('fetch', vi.fn(async () => ({ ok: true, arrayBuffer: async () => new ArrayBuffer(1) })))
  vi.stubGlobal('getCurrentScope', getCurrentScope)
  vi.stubGlobal('onScopeDispose', onScopeDispose)
})
afterEach(() => {
  vi.unstubAllGlobals()
  vi.useRealTimers()
})

async function sounds(on = true) {
  vi.stubGlobal('useState', () => ref(on))
  const { useTransactionSounds } = await import('./useTransactionSounds')
  return useTransactionSounds()
}

it('plays the card sound, and nothing when sounds are off', async () => {
  await (await sounds()).playNotice('badge')
  expect(start).toHaveBeenCalledTimes(1)
  await (await sounds(false)).playNotice('badge')
  expect(start).toHaveBeenCalledTimes(1)
})

it('plays the kids pass bell, and nothing when sounds are off', async () => {
  const on = await sounds()
  on.playKidsPass()
  await flushPromises()
  expect(start).toHaveBeenCalledTimes(1)
  const off = await sounds(false)
  off.playKidsPass()
  await flushPromises()
  expect(start).toHaveBeenCalledTimes(1)
})

it('does not play once a late tap finally lets audio start', async () => {
  vi.useFakeTimers()
  state = 'suspended'
  let allow!: () => void
  resume = () => new Promise<void>((resolve) => {
    allow = resolve
  })
  const playing = (await sounds()).playNotice('notification')
  await flushPromises()
  await vi.advanceTimersByTimeAsync(10_000)
  state = 'running'
  allow()
  await playing
  expect(start).not.toHaveBeenCalled()
})
