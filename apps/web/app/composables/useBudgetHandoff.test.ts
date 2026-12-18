// @vitest-environment happy-dom
import { mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, defineComponent, h, onMounted, onUnmounted, ref } from 'vue'
import { useBudgetHandoff } from './useBudgetHandoff'
import { budgetBaseUnits } from '~/utils/budgetAmount'
import { readLastWallet, writeLastWallet } from '~/utils/lastWallet'
import { walletBrowserLink } from '~/utils/walletBrowserLinks'

vi.mock('./useSessionKey', () => ({
  ensureSessionSigner: vi.fn(async () => ({ address: 'AppSessionKey1111111111111111111111111111111' }))
}))

const BUYER = '9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin'

function setVisibility(state: 'visible' | 'hidden') {
  Object.defineProperty(document, 'visibilityState', { value: state, configurable: true })
}

let issue: ReturnType<typeof vi.fn>
let assign: ReturnType<typeof vi.fn>

beforeEach(() => {
  issue = vi.fn(async () => ({ ticket: 'ticket-1', expires_at: 0 }))
  assign = vi.fn()
  vi.stubGlobal('ref', ref)
  vi.stubGlobal('onMounted', onMounted)
  vi.stubGlobal('onUnmounted', onUnmounted)
  vi.stubGlobal('useI18n', () => ({ t: (key: string) => key }))
  vi.stubGlobal('useAllowanceTicket', () => ({ issue }))
  vi.stubGlobal('readLastWallet', readLastWallet)
  vi.stubGlobal('writeLastWallet', writeLastWallet)
  vi.stubGlobal('walletBrowserLink', walletBrowserLink)
  vi.stubGlobal('budgetBaseUnits', budgetBaseUnits)
  vi.stubGlobal('apiErrorMessage', (_: unknown, fallback: string) => fallback)
  vi.stubGlobal('location', { href: 'https://payvand.app/budget', origin: 'https://payvand.app', assign })
  setVisibility('visible')
})

afterEach(() => {
  vi.unstubAllGlobals()
  localStorage.clear()
})

function setup(view: { limit: number, pot: number } | null = null, foreign = false) {
  const viewRef = ref(view ? { ...view, sessionKey: 'k' } : null)
  const foreignRef = ref(foreign)
  const refresh = vi.fn(async () => {})
  const deps = {
    buyer: ref(BUYER),
    activeCurrency: ref('usdc' as const),
    limitAmount: ref('50'),
    view: computed(() => viewRef.value as never),
    foreignDevice: computed(() => foreignRef.value),
    refresh,
    failure: ref(''),
    failureTitle: ref(''),
    success: ref('')
  }
  let handoff!: ReturnType<typeof useBudgetHandoff>
  const wrapper = mount(defineComponent({
    setup() {
      handoff = useBudgetHandoff(deps as never)
      return () => h('div')
    }
  }))
  return { handoff, deps, viewRef, foreignRef, refresh, wrapper }
}

describe('useBudgetHandoff', () => {
  it('asks which wallet when none is remembered, and opens nothing', async () => {
    const { handoff, wrapper } = setup()

    await handoff.handOff('save')

    expect(handoff.choosing.value).toBe('save')
    expect(issue).not.toHaveBeenCalled()
    expect(assign).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('issues a ticket for the app key and opens the approve page in the wallet', async () => {
    localStorage.setItem('payvand.last-wallet.v1', 'Solflare')
    const { handoff, wrapper } = setup()

    await handoff.handOff('save')

    expect(issue).toHaveBeenCalledWith({
      session_key: 'AppSessionKey1111111111111111111111111111111',
      currency: 'usdc',
      limit: 50,
      intent: 'save'
    })
    const link = assign.mock.calls[0]![0] as string
    expect(link).toContain('https://solflare.com/ul/v1/browse/')
    expect(decodeURIComponent(link)).toContain('https://payvand.app/approve?ticket=ticket-1')
    expect(handoff.pending.value).toBe('save')
    // The waiting notice shows the key, for matching against the wallet's page.
    expect(handoff.pendingKey.value).toBe('AppSessionKey1111111111111111111111111111111')
    wrapper.unmount()
  })

  it('says ready on return only once the chain shows the saved limit on this key', async () => {
    localStorage.setItem('payvand.last-wallet.v1', 'Phantom')
    const { handoff, deps, viewRef, refresh, wrapper } = setup({ limit: 10_000_000, pot: 10_000_000 })
    await handoff.handOff('save')

    // Back before approving: the old limit is still there.
    await handoff.checkOnReturn()
    expect(refresh).toHaveBeenCalledOnce()
    expect(deps.success.value).toBe('')
    expect(handoff.pending.value).toBe('save')

    viewRef.value = { limit: 50_000_000, pot: 50_000_000, sessionKey: 'k' }
    await handoff.checkOnReturn()
    expect(deps.success.value).toBe('budget.handoff.ready')
    expect(handoff.pending.value).toBeNull()
    expect(handoff.pendingKey.value).toBeNull()
    wrapper.unmount()
  })

  it('does not call another device’s allowance ready', async () => {
    localStorage.setItem('payvand.last-wallet.v1', 'Phantom')
    const { handoff, deps, wrapper } = setup({ limit: 1, pot: 1 }, true)
    await handoff.handOff('rotate')

    await handoff.checkOnReturn()

    expect(deps.success.value).toBe('')
    wrapper.unmount()
  })

  it('refuses a save with no usable limit before opening anything', async () => {
    localStorage.setItem('payvand.last-wallet.v1', 'Phantom')
    const { handoff, deps, wrapper } = setup()
    deps.limitAmount.value = '0'

    await handoff.handOff('save')

    expect(deps.failure.value).toBe('budget.errors.badLimit')
    expect(issue).not.toHaveBeenCalled()
    wrapper.unmount()
  })
})
