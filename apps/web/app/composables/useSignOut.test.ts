import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { useSignOut } from './useSignOut'

let calls: string[]
let signout: ReturnType<typeof vi.fn>
let disconnect: ReturnType<typeof vi.fn>
let selectWallet: ReturnType<typeof vi.fn>

beforeEach(() => {
  calls = []
  signout = vi.fn(async () => {
    calls.push('signout')
  })
  disconnect = vi.fn(async () => {
    calls.push('disconnect')
  })
  selectWallet = vi.fn(() => {
    calls.push('forget')
  })
  vi.stubGlobal('useAuth', () => ({ signout }))
  vi.stubGlobal('useSolanaWallet', () => ({ disconnect }))
  vi.stubGlobal('useSolanaWallets', () => ({ selectWallet }))
})

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('useSignOut', () => {
  it('ends the session, then the wallet connection, and forgets the wallet', async () => {
    await useSignOut().signOut()
    expect(calls).toEqual(['signout', 'disconnect', 'forget'])
    expect(selectWallet).toHaveBeenCalledWith(null)
  })

  it('still forgets the wallet when the adapter refuses to close', async () => {
    disconnect.mockRejectedValueOnce(new Error('adapter refused'))
    await expect(useSignOut().signOut()).resolves.toBeUndefined()
    expect(selectWallet).toHaveBeenCalledWith(null)
  })
})
