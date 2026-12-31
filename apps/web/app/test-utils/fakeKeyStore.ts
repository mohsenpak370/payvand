/**
 * The part of IndexedDB the kids wallet uses: one store, `add` that refuses a
 * taken key, and transactions that complete or abort after their request.
 */
export function fakeKeyStore() {
  const records = new Map<string, unknown>()
  let created = false
  const state = { broken: false }

  function request<T>(action: () => T, transaction: Record<string, unknown>) {
    const pending: Record<string, unknown> = {}
    queueMicrotask(() => {
      try {
        if (state.broken) throw new Error('disk')
        pending.result = action()
        ;(transaction.oncomplete as () => void)()
      } catch (error) {
        transaction.error = error
        ;(transaction.onabort as () => void)()
      }
    })
    return pending
  }

  const database = {
    createObjectStore: () => {
      created = true
    },
    transaction: () => {
      if (!created) throw new Error('no store')
      const transaction: Record<string, unknown> = {
        objectStore: () => ({
          get: (key: string) => request(() => records.get(key), transaction),
          add: (value: unknown, key: string) => request(() => {
            if (records.has(key)) throw new Error('ConstraintError')
            records.set(key, value)
          }, transaction),
          delete: (key: string) => request(() => records.delete(key), transaction)
        })
      }
      return transaction
    },
    close: () => {}
  }

  return {
    records,
    state,
    factory: {
      open: () => {
        const opening: Record<string, unknown> = { result: database }
        queueMicrotask(() => {
          if (!created) (opening.onupgradeneeded as () => void)()
          ;(opening.onsuccess as () => void)()
        })
        return opening
      }
    }
  }
}
