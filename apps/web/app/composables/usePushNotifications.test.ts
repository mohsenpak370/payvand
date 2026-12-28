// @vitest-environment happy-dom
import { computed, ref } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { usePushNotifications } from './usePushNotifications'

const fetchMock = vi.fn()

beforeEach(() => {
  fetchMock.mockReset()
  vi.stubGlobal('$fetch', fetchMock)
  vi.stubGlobal('ref', ref)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('onMounted', () => {})
  vi.stubGlobal('authHeaders', () => ({}))
  vi.stubGlobal('useAuth', () => ({ token: ref('token') }))
  vi.stubGlobal('useI18n', () => ({ t: (key: string) => key, locale: ref('en') }))
  vi.stubGlobal('useRuntimeConfig', () => ({ public: { apiBase: 'https://api.test' } }))
})

afterEach(() => vi.unstubAllGlobals())

describe('the test notification', () => {
  it('says how many devices took it', async () => {
    fetchMock.mockResolvedValue({ ok: true, sent: 2, failure: null })
    const push = usePushNotifications()
    await push.sendTest()
    expect(push.testSent.value).toBe(2)
    expect(push.failure.value).toBe('')
  })

  it('is a failure when no device took it, though the API answered', async () => {
    fetchMock.mockResolvedValue({ ok: false, sent: 0, failure: 'push service answered 403' })
    const push = usePushNotifications()
    await push.sendTest()
    expect(push.testSent.value).toBe(0)
    expect(push.failure.value).toBe('settings.notificationsTestFailed')
  })
})
