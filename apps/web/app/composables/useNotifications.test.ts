// @vitest-environment happy-dom
import { computed, ref, shallowRef, type Ref } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { AppNotification } from './useNotifications'

type AuthUser = { id: string, email: string }

let user: Ref<AuthUser | null>
let token: Ref<string | null>
let fetchMock: ReturnType<typeof vi.fn>
let states: Map<string, Ref<unknown>>
let useNotificationsModule: typeof import('./useNotifications')

function notice(id: string, overrides: Partial<AppNotification> = {}): AppNotification {
  return {
    id,
    kind: 'admin',
    title: `Title ${id}`,
    body: `Body ${id}`,
    url: '',
    created_at: 1,
    read_at: null,
    ...overrides
  }
}

beforeEach(async () => {
  vi.resetModules()
  user = ref({ id: 'u1', email: 'u1@example.com' })
  token = ref('token-1')
  fetchMock = vi.fn()
  states = new Map()

  vi.stubGlobal('ref', ref)
  vi.stubGlobal('shallowRef', shallowRef)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('useState', (key: string, init: () => unknown) => {
    if (key === 'auth:user') return user
    if (key === 'auth:token') return token
    if (!states.has(key)) states.set(key, ref(init()))
    return states.get(key)
  })
  vi.stubGlobal('useRuntimeConfig', () => ({ public: { apiBase: 'https://api.test' } }))
  vi.stubGlobal('authHeaders', () => ({ Authorization: 'Bearer token' }))
  vi.stubGlobal('$fetch', fetchMock)
  vi.stubGlobal('apiErrorMessage', (_error: unknown, fallback: string) => fallback)

  useNotificationsModule = await import('./useNotifications')
})

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('notificationCopy', () => {
  const t = (key: string) => ({
    'notifications.paymentReceived': 'Payment received (UI)',
    'notifications.allowanceResetTitle': 'Allowance reset (UI)',
    'notifications.allowanceResetBody': 'Allowance body (UI)'
  })[key] ?? key

  it('localizes payment titles and keeps the label and amount body', () => {
    const copy = useNotificationsModule.notificationCopy(
      notice('p', { kind: 'payment', title: 'Zahlung erhalten', body: 'Corner Pizza · 1.99 USDC' }),
      t
    )
    expect(copy).toEqual({ title: 'Payment received (UI)', body: 'Corner Pizza · 1.99 USDC' })
  })

  it('localizes both allowance lines', () => {
    const copy = useNotificationsModule.notificationCopy(
      notice('a', { kind: 'allowance', title: 'Your allowance reset', body: 'English body' }),
      t
    )
    expect(copy).toEqual({ title: 'Allowance reset (UI)', body: 'Allowance body (UI)' })
  })

  it('leaves admin messages as written', () => {
    const copy = useNotificationsModule.notificationCopy(
      notice('m', { kind: 'admin', title: 'Service update', body: 'New features are live.' }),
      t
    )
    expect(copy).toEqual({ title: 'Service update', body: 'New features are live.' })
  })
})

describe('notification polling', () => {
  it('sets the first read as baseline, then returns new unread items and updates the bell', async () => {
    const { pollNewNotifications, items, unread } = useNotificationsModule.useNotifications()
    fetchMock.mockResolvedValueOnce({ items: [notice('old')], unread: 1 })

    await expect(pollNewNotifications()).resolves.toEqual([])
    expect(items.value.map(item => item.id)).toEqual(['old'])
    expect(unread.value).toBe(1)

    fetchMock.mockResolvedValueOnce({
      items: [notice('new'), notice('old')],
      unread: 2
    })
    const fresh = await pollNewNotifications()
    expect(fresh.map(item => item.id)).toEqual(['new'])
    expect(items.value.map(item => item.id)).toEqual(['new', 'old'])
    expect(unread.value).toBe(2)

    fetchMock.mockResolvedValueOnce({
      items: [notice('new'), notice('old')],
      unread: 2
    })
    await expect(pollNewNotifications()).resolves.toEqual([])
  })

  it('does not toast an already read item or repeat a seen item', async () => {
    const { pollNewNotifications } = useNotificationsModule.useNotifications()
    fetchMock.mockResolvedValueOnce({ items: [notice('old')], unread: 0 })
    await pollNewNotifications()

    fetchMock.mockResolvedValueOnce({
      items: [notice('read', { read_at: 55 }), notice('old')],
      unread: 0
    })
    await expect(pollNewNotifications()).resolves.toEqual([])

    fetchMock.mockResolvedValueOnce({
      items: [notice('read', { read_at: 55 }), notice('old')],
      unread: 0
    })
    await expect(pollNewNotifications()).resolves.toEqual([])
  })

  it('starts a fresh baseline for another account and drops a stale response', async () => {
    const { pollNewNotifications, items, unread } = useNotificationsModule.useNotifications()
    fetchMock.mockResolvedValueOnce({ items: [notice('old')], unread: 1 })
    await pollNewNotifications()

    let release!: (value: unknown) => void
    fetchMock.mockReturnValueOnce(new Promise((resolve) => {
      release = resolve
    }))
    const pending = pollNewNotifications()
    user.value = { id: 'u2', email: 'u2@example.com' }
    token.value = 'token-2'
    release({ items: [notice('secret')], unread: 9 })
    await expect(pending).resolves.toEqual([])
    expect(items.value.map(item => item.id)).toEqual(['old'])
    expect(unread.value).toBe(1)

    fetchMock.mockResolvedValueOnce({ items: [notice('u2-first')], unread: 1 })
    await expect(pollNewNotifications()).resolves.toEqual([])
    expect(items.value.map(item => item.id)).toEqual(['u2-first'])

    fetchMock.mockResolvedValueOnce({
      items: [notice('u2-new'), notice('u2-first')],
      unread: 2
    })
    const fresh = await pollNewNotifications()
    expect(fresh.map(item => item.id)).toEqual(['u2-new'])
  })
})

describe('marking all as read', () => {
  it('zeros the count, and a list read already on its way does not bring it back', async () => {
    const { refresh, markAllRead, items, unread } = useNotificationsModule.useNotifications()
    fetchMock.mockResolvedValueOnce({ items: [notice('a'), notice('b')], unread: 2 })
    await refresh()
    expect(unread.value).toBe(2)

    let release!: (value: unknown) => void
    fetchMock.mockReturnValueOnce(new Promise((resolve) => {
      release = resolve
    }))
    const pending = refresh()
    fetchMock.mockResolvedValueOnce({ ok: true })
    await markAllRead()
    expect(unread.value).toBe(0)

    release({ items: [notice('a'), notice('b')], unread: 2 })
    await pending
    expect(unread.value).toBe(0)
    expect(items.value.every(item => item.read_at)).toBe(true)
  })

  it('keeps the count when the API refuses', async () => {
    const { refresh, markAllRead, unread } = useNotificationsModule.useNotifications()
    fetchMock.mockResolvedValueOnce({ items: [notice('a')], unread: 1 })
    await refresh()
    fetchMock.mockRejectedValueOnce(new Error('offline'))
    await expect(markAllRead()).rejects.toThrow()
    expect(unread.value).toBe(1)
  })
})
