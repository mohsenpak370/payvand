import type { ShopWithProducts } from '#shared/shop'

/**
 * Reads a shop's public menu from the Axum API. Used by SSR (the shop page)
 * and by the OG image route, where the browser's same-origin proxy does not
 * exist. Throws when the base is missing or the request fails; callers decide
 * how to degrade.
 */
export async function fetchShopMenu(shopId: string): Promise<ShopWithProducts> {
  const config = useRuntimeConfig()
  const base = String(config.apiInternalBase || '').replace(/\/+$/, '')
  if (!base) {
    throw new Error('NUXT_API_INTERNAL_BASE is not set')
  }
  return await $fetch<ShopWithProducts>(
    `${base}/api/shops/${encodeURIComponent(shopId)}/menu`
  )
}
