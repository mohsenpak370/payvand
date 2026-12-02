// @vitest-environment happy-dom
import { ref, shallowRef } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { ADMIN_PAGE_SIZE, useAdminUsers } from './useAdminUsers'

/**
 * The accounts table deletes rows one at a time and, from the batch action, a
 * whole page of them. Two failures would be silent: one refused account
 * stopping the rest, and deleting the page the table is showing leaving it
 * empty, so both are pinned here.
 */

let fetchStats: ReturnType<typeof vi.fn>
let fetchUsers: ReturnType<typeof vi.fn>
let deleteUser: ReturnType<typeof vi.fn>

function account(id: string) {
  return { id, email: `${id}@example.com`, wallet: null, created_at: 0, sessions: 0, codes: 0 }
}

/** Keeps a key and the count it was given, so both can be asserted. */
function translate(key: string, params?: { count?: number }) {
  return params?.count === undefined ? key : `${key}:${params.count}`
}

beforeEach(() => {
  fetchStats = vi.fn().mockResolvedValue({
    users: 0,
    active_sessions: 0,
    discount_codes: 0,
    pending_resets: 0
  })
  fetchUsers = vi.fn((_search: string | undefined, limit: number, offset: number) => ({
    items: [],
    total: 0,
    limit,
    offset
  }))
  deleteUser = vi.fn().mockResolvedValue({ ok: true })

  vi.stubGlobal('ref', ref)
  vi.stubGlobal('shallowRef', shallowRef)
  // The page mounts the table itself; this module only needs setup to run.
  vi.stubGlobal('onMounted', () => {})
  vi.stubGlobal('useI18n', () => ({ t: translate }))
  vi.stubGlobal('useAdminApi', () => ({ fetchStats, fetchUsers, deleteUser }))
  vi.stubGlobal('apiErrorMessage', (error: unknown, fallback: string) =>
    (error instanceof Error ? `${fallback}: ${error.message}` : fallback))
  // happy-dom leaves `confirm` unimplemented, and the deletion reads it off
  // `window`; both entry points ask before deleting anything.
  vi.stubGlobal('window', { confirm: vi.fn(() => true) })
})

afterEach(() => {
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

describe('removeUsers', () => {
  it('deletes the rest of a batch and reports how many were refused', async () => {
    const users = useAdminUsers()
    users.rows.value = [account('a'), account('b'), account('c')]
    deleteUser.mockImplementation((id: string) =>
      (id === 'b'
        ? Promise.reject(new Error('still has a session'))
        : Promise.resolve({ ok: true })))

    await users.removeUsers(users.rows.value)

    // The refusal is counted, not fatal: the accounts after it are still deleted.
    expect(deleteUser.mock.calls.map(([id]) => id)).toEqual(['a', 'b', 'c'])
    expect(fetchUsers).toHaveBeenCalledTimes(1)
    // Two of three rows went, so the table is not empty and stays on its page.
    expect(users.offset.value).toBe(0)
    expect(users.usersFailure.value).toBe('admin.users.deleteManyFailure:1')
    expect(users.usersBusy.value).toBe(false)
  })

  it('steps back a page when the rows it showed are all deleted', async () => {
    const users = useAdminUsers()
    users.offset.value = ADMIN_PAGE_SIZE
    users.rows.value = [account('a'), account('b')]

    await users.removeUsers(users.rows.value)

    expect(deleteUser).toHaveBeenCalledTimes(2)
    // The page it was showing is gone, so it reloads the one before it.
    expect(users.offset.value).toBe(0)
    expect(fetchUsers).toHaveBeenCalledTimes(1)
    expect(fetchUsers.mock.calls[0]![2]).toBe(0)
    expect(users.usersFailure.value).toBe('')
  })
})
