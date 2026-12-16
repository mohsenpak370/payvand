// @vitest-environment happy-dom
import { effectScope } from 'vue'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { useWaitForVisible } from './useWaitForVisible'

function setVisibility(state: 'visible' | 'hidden') {
  Object.defineProperty(document, 'visibilityState', { value: state, configurable: true })
}

afterEach(() => {
  setVisibility('visible')
  vi.useRealTimers()
})

describe('useWaitForVisible', () => {
  it('resolves at once when the page is visible', async () => {
    const scope = effectScope()
    const wait = scope.run(() => useWaitForVisible())!

    await expect(wait()).resolves.toBe(true)
    scope.stop()
  })

  it('waits while hidden and resolves when the page comes back', async () => {
    setVisibility('hidden')
    const scope = effectScope()
    const wait = scope.run(() => useWaitForVisible())!
    let done = false
    const pending = wait().then((visible) => {
      done = true
      return visible
    })
    await Promise.resolve()

    expect(done).toBe(false)

    setVisibility('visible')
    document.dispatchEvent(new Event('visibilitychange'))
    await expect(pending).resolves.toBe(true)
    scope.stop()
  })

  it('resolves through the poll when no visibilitychange event arrives', async () => {
    vi.useFakeTimers()
    setVisibility('hidden')
    const scope = effectScope()
    const wait = scope.run(() => useWaitForVisible())!
    const pending = wait()

    setVisibility('visible')
    await vi.advanceTimersByTimeAsync(100)
    await expect(pending).resolves.toBe(true)
    scope.stop()
  })

  it('resolves false when its scope goes away first', async () => {
    setVisibility('hidden')
    const scope = effectScope()
    const wait = scope.run(() => useWaitForVisible())!
    const pending = wait()

    scope.stop()
    await expect(pending).resolves.toBe(false)
  })
})
