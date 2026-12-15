import { createKeyPairFromPrivateKeyBytes, address } from '@vue-solana/nuxt/kit'
import { afterEach, describe, expect, it, vi } from 'vitest'

/**
 * A minimal in-memory IndexedDB: enough for one object store, transactions
 * that complete after their request, and connections that can be closed the
 * way a browser closes an idle one.
 */
function fakeIndexedDB() {
  const stores = new Map<string, Map<string, unknown>>()
  const connections = new Set<FakeDatabase>()

  class FakeRequest<T> {
    result: T | undefined
    error: DOMException | null = null
    onsuccess: (() => void) | null = null
    onerror: (() => void) | null = null
    onupgradeneeded: (() => void) | null = null
  }

  class FakeTransaction {
    oncomplete: (() => void) | null = null
    onerror: (() => void) | null = null
    onabort: (() => void) | null = null

    objectStore(name: string) {
      const map = stores.get(name)!
      const done = (request: FakeRequest<unknown>, action: () => unknown) => {
        queueMicrotask(() => {
          try {
            request.result = action()
            request.onsuccess?.()
            queueMicrotask(() => this.oncomplete?.())
          } catch (error) {
            request.error = error as DOMException
            request.onerror?.()
            this.onerror?.()
            this.onabort?.()
          }
        })
        return request
      }
      return {
        get: (key: string) => done(new FakeRequest(), () => map.get(key)),
        put: (value: unknown, key: string) => done(new FakeRequest(), () => map.set(key, value)),
        delete: (key: string) => done(new FakeRequest(), () => map.delete(key))
      }
    }
  }

  class FakeDatabase {
    closed = false

    get objectStoreNames() {
      return { contains: (name: string) => stores.has(name) }
    }

    constructor() {
      connections.add(this)
    }

    createObjectStore(name: string) {
      if (!stores.has(name)) stores.set(name, new Map())
    }

    transaction(name: string, _mode: IDBTransactionMode) {
      if (this.closed) throw new DOMException('The database connection is closing.', 'InvalidStateError')
      if (!stores.has(name)) throw new Error(`No store named ${name}`)
      return new FakeTransaction()
    }

    close() {
      this.closed = true
      connections.delete(this)
    }
  }

  return {
    factory: {
      open() {
        const request = new FakeRequest<FakeDatabase>()
        queueMicrotask(() => {
          const database = new FakeDatabase()
          request.result = database
          request.onupgradeneeded?.()
          request.onsuccess?.()
        })
        return request
      }
    },
    preload(store: string, key: string, value: unknown) {
      if (!stores.has(store)) stores.set(store, new Map())
      stores.get(store)!.set(key, value)
    },
    closeConnections() {
      for (const database of connections) database.close()
    }
  }
}

const buyer = address('B8V5fS6rPD9P9Hhw6xYJ2Kf7UEfFQHhBb4HfCxRxJJPb')

afterEach(() => {
  vi.unstubAllGlobals()
  vi.resetModules()
})

describe('session key storage', () => {
  it('finds the stored key after the browser closes the cached IndexedDB connection', async () => {
    const fake = fakeIndexedDB()
    const keyPair = await createKeyPairFromPrivateKeyBytes(new Uint8Array(32).fill(7), false)
    fake.preload('keys', buyer, keyPair)
    vi.stubGlobal('indexedDB', fake.factory)
    vi.stubGlobal('appT', (key: string) => key)

    const { peekSessionSigner } = await import('./useSessionKey')

    const first = await peekSessionSigner(buyer)
    expect(first?.address).toBeTypeOf('string')

    // The page is still open; the browser drops the connection it was holding.
    fake.closeConnections()

    const second = await peekSessionSigner(buyer)
    expect(second?.address).toBe(first?.address)
  })
})
