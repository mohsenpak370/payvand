// @vitest-environment happy-dom
import { flushPromises } from '@vue/test-utils'
import { computed, reactive, ref, shallowRef, watch, type Ref } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { ProgressResponse } from './useProfileProgress'

type AuthUser = { id: string, email: string }

let user: Ref<AuthUser | null>
let token: Ref<string | null>
let progressResponse: ProgressResponse
let notificationsResponse: { items: unknown[], unread: number }
let fetchMock: ReturnType<typeof vi.fn>
let cleanups: Array<() => void>
const playNotice = vi.fn()
let watchModule: typeof import('./useNoticeWatch')
let noticeModule: typeof import('./useAppNotices')

function progressWith(earned: Array<{ key: string, awarded_at: number }>): ProgressResponse {
  const keys = ['wallet_ready', 'open_for_business', 'first_sale']
  return {
    xp: 20,
    level: {
      number: 1,
      key: 'newcomer',
      min_xp: 0,
      next: { number: 2, key: 'starter', min_xp: 50 }
    },
    badges: keys.map((key) => {
      const found = earned.find(item => item.key === key)
      return {
        key,
        earned: !!found,
        awarded_at: found?.awarded_at ?? null,
        progress: found ? 1 : 0,
        target: 1
      }
    })
  }
}

function notification(id: string) {
  return {
    id,
    kind: 'admin',
    title: `Title ${id}`,
    body: `Body ${id}`,
    url: '',
    created_at: 1,
    read_at: null
  }
}

beforeEach(async () => {
  vi.resetModules()
  playNotice.mockClear()
  vi.doMock('./useTransactionSounds', () => ({ useTransactionSounds: () => ({ playNotice }) }))
  vi.useFakeTimers()
  user = ref({ id: 'u1', email: 'u1@example.com' })
  token = ref('token-1')
  progressResponse = progressWith([])
  notificationsResponse = { items: [], unread: 0 }
  cleanups = []

  fetchMock = vi.fn(async (url: string) => {
    if (url.endsWith('/api/me/progress')) return progressResponse
    if (url.endsWith('/api/me/notifications')) return notificationsResponse
    throw new Error(`unexpected fetch: ${url}`)
  })

  vi.stubGlobal('ref', ref)
  vi.stubGlobal('reactive', reactive)
  vi.stubGlobal('shallowRef', shallowRef)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('watch', watch)
  vi.stubGlobal('onBeforeUnmount', (fn: () => void) => cleanups.push(fn))
  vi.stubGlobal('useState', (key: string) => {
    if (key === 'auth:user') return user
    if (key === 'auth:token') return token
    return ref(null)
  })
  vi.stubGlobal('useRuntimeConfig', () => ({ public: { apiBase: 'https://api.test' } }))
  vi.stubGlobal('useI18n', () => ({
    t: (key: string, params?: Record<string, unknown>) =>
      (params && 'badge' in params ? `${key}:${params.badge}` : key)
  }))
  vi.stubGlobal('useRoute', () => reactive({ fullPath: '/' }))
  vi.stubGlobal('authHeaders', () => ({ Authorization: 'Bearer token' }))
  vi.stubGlobal('$fetch', fetchMock)
  vi.stubGlobal('apiErrorMessage', (_error: unknown, fallback: string) => fallback)

  watchModule = await import('./useNoticeWatch')
  noticeModule = await import('./useAppNotices')
})

afterEach(() => {
  for (const cleanup of cleanups) cleanup()
  vi.clearAllTimers()
  vi.useRealTimers()
  vi.doUnmock('./useTransactionSounds')
  vi.unstubAllGlobals()
})

async function settlePoll() {
  await flushPromises()
  await vi.advanceTimersByTimeAsync(0)
}

describe('badge toast detection', () => {
  it('checks at once when asked, and again when asked during a check', async () => {
    watchModule.useNoticeWatch()
    await settlePoll()
    const before = fetchMock.mock.calls.length

    progressResponse = progressWith([{ key: 'first_sale', awarded_at: 20 }])
    watchModule.askForNoticeCheck()
    watchModule.askForNoticeCheck()
    await settlePoll()

    expect(fetchMock.mock.calls.length).toBe(before + 4)
    expect(noticeModule.useAppNotices().notices.value).toHaveLength(1)
  })

  it('checks for the next account when the last one was still being read', async () => {
    let answerFirst = () => {}
    fetchMock.mockImplementationOnce(() => new Promise((resolve) => {
      answerFirst = () => resolve(notificationsResponse)
    }))
    watchModule.useNoticeWatch()
    await settlePoll()

    user.value = { id: 'u2', email: 'u2@example.com' }
    token.value = 'token-2'
    await settlePoll()
    fetchMock.mockClear()
    answerFirst()
    await settlePoll()
    expect(fetchMock).toHaveBeenCalledWith(expect.stringMatching(/\/api\/me\/progress$/), expect.anything())
  })

  it('sets the first read as baseline, shows a newly earned badge once, then dismisses it', async () => {
    progressResponse = progressWith([{ key: 'wallet_ready', awarded_at: 10 }])
    watchModule.useNoticeWatch()
    await settlePoll()

    const { notices } = noticeModule.useAppNotices()
    expect(notices.value).toHaveLength(0)

    progressResponse = progressWith([
      { key: 'wallet_ready', awarded_at: 10 },
      { key: 'first_sale', awarded_at: 20 }
    ])
    await vi.advanceTimersByTimeAsync(60_000)
    await settlePoll()

    expect(notices.value).toHaveLength(1)
    expect(notices.value[0]).toMatchObject({
      kicker: 'notices.achievementTitle',
      title: 'profile.progress.badges.first_sale.name',
      body: 'notices.achievementBody:profile.progress.badges.first_sale.name',
      image: '/badges/first-sale.svg',
      to: '/profile?tab=progress'
    })

    await vi.advanceTimersByTimeAsync(6_000)
    expect(notices.value).toHaveLength(0)

    await vi.advanceTimersByTimeAsync(54_000)
    await settlePoll()
    expect(notices.value).toHaveLength(0)
  })

  it('does not show a badge that was already earned before the app opened', async () => {
    progressResponse = progressWith([{ key: 'wallet_ready', awarded_at: 10 }])
    watchModule.useNoticeWatch()
    await settlePoll()
    await vi.advanceTimersByTimeAsync(60_000)
    await settlePoll()

    expect(noticeModule.useAppNotices().notices.value).toHaveLength(0)
  })
})

describe('notification toast detection', () => {
  it('localizes payment and allowance toasts in the app language', async () => {
    watchModule.useNoticeWatch()
    await settlePoll()

    notificationsResponse = {
      items: [
        { ...notification('p'), kind: 'payment', title: 'Payment received', body: 'Shop · 1.99 USDC' },
        { ...notification('a'), kind: 'allowance', title: 'Your allowance reset', body: 'English body' }
      ],
      unread: 2
    }
    await vi.advanceTimersByTimeAsync(60_000)
    await settlePoll()

    const notices = noticeModule.useAppNotices().notices.value
    expect(notices).toHaveLength(2)
    expect(notices.find(item => item.title === 'notifications.paymentReceived')).toMatchObject({
      title: 'notifications.paymentReceived',
      body: 'Shop · 1.99 USDC',
      to: '/notifications'
    })
    expect(notices.find(item => item.title === 'notifications.allowanceResetTitle')).toMatchObject({
      title: 'notifications.allowanceResetTitle',
      body: 'notifications.allowanceResetBody',
      to: '/notifications'
    })
  })

  it('shows only notifications that arrive after the baseline and opens the notifications page', async () => {
    notificationsResponse = { items: [notification('old')], unread: 1 }
    watchModule.useNoticeWatch()
    await settlePoll()
    expect(noticeModule.useAppNotices().notices.value).toHaveLength(0)

    notificationsResponse = {
      items: [notification('new'), notification('old')],
      unread: 2
    }
    await vi.advanceTimersByTimeAsync(60_000)
    await settlePoll()

    const { notices } = noticeModule.useAppNotices()
    expect(notices.value).toHaveLength(1)
    expect(notices.value[0]).toMatchObject({
      kicker: 'notices.notificationTitle',
      title: 'Title new',
      body: 'Body new',
      to: '/notifications'
    })
  })
})

describe('the sound a card makes', () => {
  async function nextPoll() {
    await vi.advanceTimersByTimeAsync(60_000)
    await settlePoll()
  }

  it('is silent for what was already there, then plays once per check', async () => {
    notificationsResponse = { items: [notification('old')], unread: 1 }
    progressResponse = progressWith([{ key: 'wallet_ready', awarded_at: 10 }])
    watchModule.useNoticeWatch()
    await settlePoll()
    expect(playNotice).not.toHaveBeenCalled()

    notificationsResponse = { items: [notification('b'), notification('a'), notification('old')], unread: 3 }
    await nextPoll()
    expect(playNotice.mock.calls).toEqual([['notification']])

    await nextPoll()
    expect(playNotice).toHaveBeenCalledTimes(1)
  })

  it('plays only the badge sound when a badge and a notification arrive together', async () => {
    watchModule.useNoticeWatch()
    await settlePoll()
    notificationsResponse = { items: [notification('sale')], unread: 1 }
    progressResponse = progressWith([{ key: 'first_sale', awarded_at: 20 }])
    await nextPoll()
    expect(playNotice.mock.calls).toEqual([['badge']])
  })
})
