// @vitest-environment happy-dom
import { mount } from '@vue/test-utils'
import { afterEach, describe, expect, it, vi } from 'vitest'
import KidsConfetti from './KidsConfetti.vue'

function setReducedMotion(reduce: boolean) {
  Object.defineProperty(window, 'matchMedia', {
    configurable: true,
    value: vi.fn(() => ({ matches: reduce }))
  })
}

afterEach(() => {
  vi.useRealTimers()
})

describe('KidsConfetti', () => {
  it('shows a burst of paper and ends when it has fallen', () => {
    setReducedMotion(false)
    vi.useFakeTimers()
    const wrapper = mount(KidsConfetti)

    expect(wrapper.find('.kids-confetti').exists()).toBe(true)
    expect(wrapper.findAll('.kids-confetti-piece')).toHaveLength(44)
    expect(wrapper.emitted('done')).toBeUndefined()

    vi.advanceTimersByTime(2_700)
    expect(wrapper.emitted('done')).toHaveLength(1)
  })

  it('stays off with reduced motion and ends at once', () => {
    setReducedMotion(true)
    vi.useFakeTimers()
    const wrapper = mount(KidsConfetti)

    expect(wrapper.find('.kids-confetti').exists()).toBe(false)
    expect(wrapper.findAll('.kids-confetti-piece')).toHaveLength(0)
    expect(wrapper.emitted('done')).toHaveLength(1)

    vi.advanceTimersByTime(10_000)
    expect(wrapper.emitted('done')).toHaveLength(1)
  })
})
