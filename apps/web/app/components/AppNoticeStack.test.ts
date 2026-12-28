// @vitest-environment happy-dom
import { mount } from '@vue/test-utils'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { nextTick, ref } from 'vue'

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

describe('AppNoticeStack', () => {
  it('sits above the header and counts down for as long as the card stays', async () => {
    vi.useFakeTimers()
    vi.stubGlobal('ref', ref)
    vi.stubGlobal('useNoticeWatch', () => {})
    const { NOTICE_MS, useAppNotices } = await import('~/composables/useAppNotices')
    const { default: AppNoticeStack } = await import('./AppNoticeStack.vue')
    const wrapper = mount(AppNoticeStack, {
      global: { stubs: { UIcon: true, UButton: true, TransitionGroup: false }, mocks: { $t: (key: string) => key } }
    })
    // The header is z-50 and comes later in the page.
    expect(wrapper.find('[aria-live]').classes()).toContain('z-[100]')

    useAppNotices().push({ kicker: 'Badge', title: 'First sale', body: 'Body', to: '/profile' })
    await nextTick()
    const bar = wrapper.find('.animate-notice-countdown')
    expect(bar.attributes('style')).toContain(`${NOTICE_MS}ms`)

    await vi.advanceTimersByTimeAsync(NOTICE_MS)
    expect(useAppNotices().notices.value).toHaveLength(0)
  })
})
