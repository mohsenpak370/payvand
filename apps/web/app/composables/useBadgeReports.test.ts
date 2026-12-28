// @vitest-environment happy-dom
import { flushPromises, mount } from '@vue/test-utils'
import { defineComponent, nextTick, onBeforeUnmount, onMounted, ref, watch, type Ref } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const askForNoticeCheck = vi.fn()
let user: Ref<{ id: string } | null>
let fetchMock: ReturnType<typeof vi.fn>
let reports: typeof import('./useBadgeReports')

function host(setup: () => void) {
  return mount(defineComponent({
    setup() {
      setup()
      return () => null
    }
  }))
}

const pagesSent = () => fetchMock.mock.calls.map(call => call[1].body?.page)

beforeEach(async () => {
  vi.resetModules()
  vi.useFakeTimers()
  askForNoticeCheck.mockClear()
  vi.doMock('./useNoticeWatch', () => ({ askForNoticeCheck }))
  user = ref({ id: 'u1' })
  vi.doMock('./auth/session', () => ({ useAuthState: () => ({ user }) }))
  fetchMock = vi.fn(async () => ({ recorded: true }))
  vi.stubGlobal('$fetch', fetchMock)
  vi.stubGlobal('authHeaders', () => ({}))
  vi.stubGlobal('useRuntimeConfig', () => ({ public: { apiBase: 'https://api.test' } }))
  vi.stubGlobal('watch', watch)
  vi.stubGlobal('onMounted', onMounted)
  vi.stubGlobal('onBeforeUnmount', onBeforeUnmount)
  reports = await import('./useBadgeReports')
})

afterEach(() => {
  vi.useRealTimers()
  vi.doUnmock('./useNoticeWatch')
  vi.doUnmock('./auth/session')
  vi.unstubAllGlobals()
})

describe('usePageVisit', () => {
  it('reports a page once it stayed open, once per account', async () => {
    const first = host(() => reports.usePageVisit(() => 'terms'))
    expect(fetchMock).not.toHaveBeenCalled()
    await vi.advanceTimersByTimeAsync(reports.VISIT_MS)
    expect(pagesSent()).toEqual(['terms'])
    expect(askForNoticeCheck).toHaveBeenCalledTimes(1)
    first.unmount()

    host(() => reports.usePageVisit(() => 'terms'))
    await vi.advanceTimersByTimeAsync(reports.VISIT_MS)
    expect(fetchMock).toHaveBeenCalledTimes(1)

    user.value = { id: 'u2' }
    await nextTick()
    await vi.advanceTimersByTimeAsync(reports.VISIT_MS)
    expect(fetchMock).toHaveBeenCalledTimes(2)
  })

  it('skips a page left early, and follows from one guide to the next', async () => {
    const slug = ref('one')
    const page = host(() => reports.usePageVisit(() => `learn/${slug.value}`))
    await vi.advanceTimersByTimeAsync(reports.VISIT_MS - 1)
    slug.value = 'two'
    await nextTick()
    await vi.advanceTimersByTimeAsync(reports.VISIT_MS)
    expect(pagesSent()).toEqual(['learn/two'])

    slug.value = 'three'
    await nextTick()
    page.unmount()
    await vi.advanceTimersByTimeAsync(reports.VISIT_MS)
    expect(fetchMock).toHaveBeenCalledTimes(1)
  })

  it('stays quiet signed out and tries again after a failure', async () => {
    user.value = null
    const page = host(() => reports.usePageVisit(() => 'privacy'))
    await vi.advanceTimersByTimeAsync(reports.VISIT_MS)
    expect(fetchMock).not.toHaveBeenCalled()

    fetchMock.mockRejectedValueOnce(new Error('down'))
    user.value = { id: 'u1' }
    await nextTick()
    await vi.advanceTimersByTimeAsync(reports.VISIT_MS)
    page.unmount()
    host(() => reports.usePageVisit(() => 'privacy'))
    await vi.advanceTimersByTimeAsync(reports.VISIT_MS)
    expect(fetchMock).toHaveBeenCalledTimes(2)
    expect(askForNoticeCheck).toHaveBeenCalledTimes(1)
  })
})

describe('useAllowanceReport', () => {
  it('asks when an allowance shows, and once more when the API missed it', async () => {
    const open = ref(false)
    fetchMock.mockResolvedValueOnce({ recorded: false })
    host(() => reports.useAllowanceReport(() => open.value))
    await flushPromises()
    expect(fetchMock).not.toHaveBeenCalled()

    open.value = true
    await flushPromises()
    expect(fetchMock).toHaveBeenCalledTimes(1)
    expect(askForNoticeCheck).not.toHaveBeenCalled()
    await vi.advanceTimersByTimeAsync(60_000)
    expect(fetchMock).toHaveBeenCalledTimes(2)
    expect(askForNoticeCheck).toHaveBeenCalledTimes(1)
  })
})
