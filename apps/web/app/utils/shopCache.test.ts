import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Product, ShopWithProducts } from '#shared/shop'
import {
  clearShopCache,
  peekShopCache,
  readThroughShopCache,
  withProduct,
  writeThroughShopCache
} from './shopCache'

/** A kept shop must never outlive the write, the refusal or the session that ended it. */

const item = (name: string) => ({ id: 'p1', name }) as Product
const shop = (name: string) => ({ id: 's1', products: [item(name)] }) as unknown as ShopWithProducts
const read = (name: string) => readThroughShopCache('s1', 'shop', async () => shop(name))
const keptName = () => peekShopCache('s1').shop?.products[0]?.name

function deferred<T>() {
  let resolve!: (value: T) => void
  const promise = new Promise<T>((done) => {
    resolve = done
  })
  return { promise, resolve }
}

beforeEach(() => clearShopCache())

describe('shop cache', () => {
  it('keeps a read and applies a saved product to it', async () => {
    await read('Old')
    await writeThroughShopCache('s1', async () => item('New'), withProduct)
    expect(keptName()).toBe('New')
  })

  it('shares one request between simultaneous reads, but not later ones', async () => {
    const fetcher = vi.fn(async () => shop('Old'))
    await Promise.all([
      readThroughShopCache('s1', 'shop', fetcher),
      readThroughShopCache('s1', 'shop', fetcher)
    ])
    expect(fetcher).toHaveBeenCalledTimes(1)
    await readThroughShopCache('s1', 'shop', fetcher)
    expect(fetcher).toHaveBeenCalledTimes(2)
  })

  it('does not let a read from before a write undo it', async () => {
    await read('Old')
    const slow = deferred<ShopWithProducts>()
    const pending = readThroughShopCache('s1', 'shop', () => slow.promise)
    await writeThroughShopCache('s1', async () => item('New'), withProduct)
    slow.resolve(shop('Old'))
    await pending
    expect(keptName()).toBe('New')
  })

  it('drops the copy after a failed write or a refused read, not after a lost connection', async () => {
    await read('Old')
    await expect(readThroughShopCache('s1', 'shop', () => Promise.reject(new Error('offline')))).rejects.toThrow()
    expect(keptName()).toBe('Old')

    await expect(readThroughShopCache('s1', 'shop', () => Promise.reject({ status: 404 }))).rejects.toBeDefined()
    expect(keptName()).toBeUndefined()

    await read('Old')
    await expect(writeThroughShopCache('s1', () => Promise.reject(new Error('timeout')), withProduct)).rejects.toThrow()
    expect(keptName()).toBeUndefined()
  })

  it('ignores a read that answers after the session changed', async () => {
    const slow = deferred<ShopWithProducts>()
    const pending = readThroughShopCache('s1', 'shop', () => slow.promise)
    clearShopCache()
    slow.resolve(shop('Someone else'))
    await pending
    expect(keptName()).toBeUndefined()
  })
})
