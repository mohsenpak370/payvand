import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { computed, ref, shallowRef, type Ref } from 'vue'
import type { SubscriptionStatus } from './useSubscription'

/** The purchase is module state, so it must not follow a seller out of their account. */

let states: Map<string, Ref<unknown>>
let answer: (status: SubscriptionStatus) => void
let purchaseModule: typeof import('./useSubscriptionPurchase')
let sessionModule: typeof import('./auth/session')

const expired = { active: false, expired: true, quotes: [], rates_available: false } as unknown as SubscriptionStatus
const session = (id: string) => ({ token: `token-${id}`, user: { id, email: '', username: null, wallet: null, created_at: 0 } })

beforeEach(async () => {
  vi.resetModules()
  states = new Map()
  vi.stubGlobal('ref', ref)
  vi.stubGlobal('shallowRef', shallowRef)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('useState', (key: string, init: () => unknown) => {
    if (!states.has(key)) states.set(key, ref(init()))
    return states.get(key)
  })
  vi.stubGlobal('useSubscription', () => ({
    peekPending: () => '',
    status: () => new Promise<SubscriptionStatus>((resolve) => {
      answer = resolve
    })
  }))
  vi.stubGlobal('useBudget', () => ({}))
  vi.stubGlobal('useSolanaWallet', () => ({ publicKey: ref(null) }))
  vi.stubGlobal('useI18n', () => ({ t: (key: string) => key }))
  vi.stubGlobal('useRuntimeConfig', () => ({ public: { cluster: 'devnet' } }))
  vi.doMock('./useSessionKey', () => ({ peekSessionSigner: vi.fn() }))
  sessionModule = await import('./auth/session')
  purchaseModule = await import('./useSubscriptionPurchase')
})
afterEach(() => {
  vi.doUnmock('./useSessionKey')
  vi.unstubAllGlobals()
})

it('forgets the status when the account signs out, but not when it signs in again', async () => {
  const auth = sessionModule.useAuthState()
  auth.persist(session('a'))
  const purchase = purchaseModule.useSubscriptionPurchase()
  const loaded = purchase.load()
  answer(expired)
  await loaded
  expect(purchase.expired.value).toBe(true)

  auth.persist(session('a'))
  expect(purchase.expired.value).toBe(true)

  auth.clear()
  expect(purchase.status.value).toBeNull()
})

it('drops an answer that was meant for the previous account', async () => {
  const auth = sessionModule.useAuthState()
  auth.persist(session('a'))
  const purchase = purchaseModule.useSubscriptionPurchase()
  const loaded = purchase.load()
  auth.persist(session('b'))
  answer(expired)
  await loaded
  expect(purchase.status.value).toBeNull()
  expect(purchase.loading.value).toBe(false)
})
