// @vitest-environment happy-dom
import { computed, ref } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { useWalletDisconnect } from './useWalletDisconnect'

const ADDRESS = '9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin'
const OTHER = '7EcDhSYGxXyscszYEp35KHN8vvw3svAuLKTzXwCFLtV'

let user: ReturnType<typeof ref<{ wallet: string | null }>>
let publicKey: ReturnType<typeof ref<string | null>>
let disconnect: ReturnType<typeof vi.fn>
let unlinkWallet: ReturnType<typeof vi.fn>
let selectWallet: ReturnType<typeof vi.fn>
let loadBudget: ReturnType<typeof vi.fn>
let loadTokenBudget: ReturnType<typeof vi.fn>

beforeEach(() => {
  user = ref({ wallet: ADDRESS })
  publicKey = ref<string | null>(ADDRESS)
  disconnect = vi.fn(async () => {})
  unlinkWallet = vi.fn(async () => {})
  selectWallet = vi.fn()
  loadBudget = vi.fn(async () => null)
  loadTokenBudget = vi.fn(async () => null)

  vi.stubGlobal('ref', ref)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('useI18n', () => ({ t: (key: string) => key }))
  vi.stubGlobal('useAuth', () => ({ user }))
  vi.stubGlobal('useWalletAuth', () => ({ unlinkWallet }))
  vi.stubGlobal('useSolanaWallet', () => ({ publicKey, disconnect }))
  vi.stubGlobal('useSolanaWallets', () => ({ selectWallet }))
  vi.stubGlobal('useBudget', () => ({ loadBudget, loadTokenBudget }))
  vi.stubGlobal('useRuntimeConfig', () => ({ public: { cluster: 'devnet' } }))
  vi.stubGlobal('currenciesForCluster', () => ['sol', 'usdc', 'eurc'])
  vi.stubGlobal('mintForCurrency', (currency: string) => `${currency}-mint`)
  vi.stubGlobal('apiErrorMessage', (error: unknown, fallback: string) =>
    error instanceof Error ? error.message : fallback
  )
})

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('useWalletDisconnect open-allowance guard', () => {
  it('blocks unlink when the SOL allowance is open', async () => {
    loadBudget.mockResolvedValueOnce({ monthlyLimit: 1 })
    const wallet = useWalletDisconnect()

    await wallet.disconnectNow()

    expect(loadBudget).toHaveBeenCalledWith(ADDRESS, { force: true })
    expect(unlinkWallet).not.toHaveBeenCalled()
    expect(disconnect).not.toHaveBeenCalled()
    expect(wallet.blocked.value).toBe(true)
    expect(wallet.failure.value).toBe('profile.unlinkBlocked')
    expect(wallet.disconnecting.value).toBe(false)
  })

  it('blocks unlink when a stablecoin allowance is open', async () => {
    loadTokenBudget.mockImplementation(async (_address: string, mint: string) =>
      mint === 'usdc-mint' ? { monthlyLimit: 1 } : null
    )
    const wallet = useWalletDisconnect()

    await wallet.disconnectNow()

    expect(unlinkWallet).not.toHaveBeenCalled()
    expect(wallet.blocked.value).toBe(true)
    expect(wallet.failure.value).toBe('profile.unlinkBlocked')
  })

  it('unlinks when no allowance is open', async () => {
    const wallet = useWalletDisconnect()

    await wallet.disconnectNow()

    expect(unlinkWallet).toHaveBeenCalledOnce()
    expect(disconnect).toHaveBeenCalledOnce()
    expect(selectWallet).toHaveBeenCalledWith(null)
    expect(wallet.blocked.value).toBe(false)
    expect(wallet.failure.value).toBe('')
  })

  it('blocks a plain disconnect when the connected wallet has an open SOL allowance', async () => {
    user = ref({ wallet: null })
    loadBudget.mockResolvedValueOnce({ monthlyLimit: 1 })
    const wallet = useWalletDisconnect()

    await wallet.disconnectNow()

    expect(loadBudget).toHaveBeenCalledWith(ADDRESS, { force: true })
    expect(unlinkWallet).not.toHaveBeenCalled()
    expect(disconnect).not.toHaveBeenCalled()
    expect(selectWallet).not.toHaveBeenCalled()
    expect(wallet.blocked.value).toBe(true)
    expect(wallet.failure.value).toBe('profile.unlinkBlocked')
    expect(wallet.disconnecting.value).toBe(false)
  })

  it('disconnects a wallet with no allowance even when it is not linked', async () => {
    user = ref({ wallet: null })
    const wallet = useWalletDisconnect()

    await wallet.disconnectNow()

    expect(unlinkWallet).not.toHaveBeenCalled()
    expect(disconnect).toHaveBeenCalledOnce()
    expect(selectWallet).toHaveBeenCalledWith(null)
    expect(wallet.blocked.value).toBe(false)
    expect(wallet.failure.value).toBe('')
  })

  it('checks the connected wallet as well when it differs from the linked one', async () => {
    user = ref({ wallet: ADDRESS })
    publicKey.value = OTHER
    loadBudget.mockImplementation(async (address: string) =>
      address === ADDRESS ? { monthlyLimit: 1 } : null
    )
    const wallet = useWalletDisconnect()

    await wallet.disconnectNow({ unlinkLinked: true })

    expect(loadBudget).toHaveBeenCalledWith(OTHER, { force: true })
    expect(loadBudget).toHaveBeenCalledWith(ADDRESS, { force: true })
    expect(unlinkWallet).not.toHaveBeenCalled()
    expect(disconnect).not.toHaveBeenCalled()
    expect(wallet.blocked.value).toBe(true)
    expect(wallet.failure.value).toBe('profile.unlinkBlocked')
  })

  it('maps the API allowance conflict to the blocked state', async () => {
    unlinkWallet.mockRejectedValueOnce(
      Object.assign(new Error('Monthly allowance is open'), { statusCode: 409 })
    )
    const wallet = useWalletDisconnect()

    await wallet.disconnectNow()

    expect(unlinkWallet).toHaveBeenCalledOnce()
    expect(disconnect).not.toHaveBeenCalled()
    expect(wallet.blocked.value).toBe(true)
    expect(wallet.failure.value).toBe('profile.unlinkBlocked')
  })

  it('keeps other unlink errors as generic failures', async () => {
    unlinkWallet.mockRejectedValueOnce(
      Object.assign(new Error('Server unavailable'), { statusCode: 500 })
    )
    const wallet = useWalletDisconnect()

    await wallet.disconnectNow()

    expect(wallet.blocked.value).toBe(false)
    expect(wallet.failure.value).toBe('Server unavailable')
  })

  it('stops when the allowance read fails, instead of treating the wallet as empty', async () => {
    user = ref({ wallet: null })
    loadBudget.mockRejectedValueOnce(new Error('RPC read failed'))
    const wallet = useWalletDisconnect()

    await wallet.disconnectNow()

    expect(unlinkWallet).not.toHaveBeenCalled()
    expect(disconnect).not.toHaveBeenCalled()
    expect(wallet.blocked.value).toBe(false)
    expect(wallet.failure.value).toBe('RPC read failed')
    expect(wallet.disconnecting.value).toBe(false)
  })
})
