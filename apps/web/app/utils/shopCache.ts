import type { Product, Shop, ShopWithProducts } from '#shared/shop'
import type { ShopDiscount } from '~/composables/useShop'
import { httpStatus } from '~/utils/httpStatus'

/**
 * What the seller's shop pages last read, kept in memory so coming back to a
 * shop draws it at once while a fresh read runs behind it.
 *
 * It lives as long as the tab and belongs to one session: `useAuthState` clears
 * it whenever an account signs in or out. It is never filled on the server,
 * where a module is shared by every visitor.
 */
export interface CachedShop {
  shop?: ShopWithProducts
  categories?: string[]
  discounts?: ShopDiscount[]
}

const entries = new Map<string, CachedShop>()
/** Reads on their way, so three cards opening one shop ask for it once. */
const inflight = new Map<string, { stamp: string, request: Promise<unknown> }>()
const revisions = new Map<string, number>()
let session = 0

/**
 * Changes whenever a shop is written or the session changes. A read that
 * started under another stamp may hold data from before the write.
 */
export function shopCacheStamp(shopId: string): string {
  return `${session}:${revisions.get(shopId) ?? 0}`
}

function bump(shopId: string): void {
  revisions.set(shopId, (revisions.get(shopId) ?? 0) + 1)
}

export function peekShopCache(shopId: string): CachedShop {
  return entries.get(shopId) ?? {}
}

export function clearShopCache(): void {
  session += 1
  entries.clear()
  inflight.clear()
  revisions.clear()
}

/**
 * Keeps shops that came with the whole list, except one that was written since
 * that list was asked for: the list may still hold it as it was.
 */
export async function readShopList(
  fetcher: () => Promise<ShopWithProducts[]>
): Promise<ShopWithProducts[]> {
  if (import.meta.server) return await fetcher()
  const startedIn = session
  const before = new Map(revisions)
  const shops = await fetcher()
  if (session !== startedIn) return shops
  return shops.map((shop) => {
    if (before.get(shop.id) !== revisions.get(shop.id)) return peekShopCache(shop.id).shop ?? shop
    entries.set(shop.id, { ...peekShopCache(shop.id), shop })
    return shop
  })
}

/** Always asks the API; keeps the answer unless a write overtook it. */
export async function readThroughShopCache<K extends keyof CachedShop>(
  shopId: string,
  field: K,
  fetcher: () => Promise<NonNullable<CachedShop[K]>>
): Promise<NonNullable<CachedShop[K]>> {
  if (import.meta.server) return await fetcher()

  const key = `${shopId}:${field}`
  const stamp = shopCacheStamp(shopId)
  const running = inflight.get(key)
  if (running?.stamp === stamp) {
    return await (running.request as Promise<NonNullable<CachedShop[K]>>)
  }

  const request = fetcher()
  inflight.set(key, { stamp, request })
  try {
    const value = await request
    if (shopCacheStamp(shopId) === stamp) {
      entries.set(shopId, { ...peekShopCache(shopId), [field]: value })
    }
    return value
  } catch (error) {
    // A refusal (deleted shop, ended session) makes the kept copy wrong. A
    // dropped connection says nothing about it.
    const status = httpStatus(error)
    if (status && status >= 400 && status < 500 && shopCacheStamp(shopId) === stamp) {
      entries.delete(shopId)
    }
    throw error
  } finally {
    if (inflight.get(key)?.request === request) inflight.delete(key)
  }
}

/**
 * Runs a write and applies its answer to the kept copy. A failed write may
 * still have reached the database, so it drops the copy instead.
 */
export async function writeThroughShopCache<T>(
  shopId: string,
  request: () => Promise<T>,
  apply: (cached: CachedShop, answer: T) => CachedShop
): Promise<T> {
  if (import.meta.server) return await request()

  const startedIn = session
  // Before and after: a read started on either side of the write is suspect.
  bump(shopId)
  try {
    const answer = await request()
    if (session === startedIn) {
      const cached = entries.get(shopId)
      if (cached) entries.set(shopId, apply(cached, answer))
    }
    return answer
  } catch (error) {
    if (session === startedIn) entries.delete(shopId)
    throw error
  } finally {
    bump(shopId)
  }
}

export function withProducts(
  cached: CachedShop,
  change: (products: Product[]) => Product[]
): CachedShop {
  if (!cached.shop) return cached
  return { ...cached, shop: { ...cached.shop, products: change(cached.shop.products) } }
}

export function withProduct(cached: CachedShop, product: Product): CachedShop {
  return withProducts(cached, products =>
    products.map(item => (item.id === product.id ? product : item))
  )
}

/** A saved shop answers without its products or rating, so those are kept. */
export function withShop(cached: CachedShop, shop: Shop): CachedShop {
  return cached.shop ? { ...cached, shop: { ...cached.shop, ...shop } } : cached
}

export function withDiscounts(
  cached: CachedShop,
  change: (discounts: ShopDiscount[]) => ShopDiscount[]
): CachedShop {
  return cached.discounts ? { ...cached, discounts: change(cached.discounts) } : cached
}
