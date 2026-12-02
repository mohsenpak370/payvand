import type { ShopWithProducts } from '~/composables/useShop'

/**
 * Prefetches a shop's public menu once, shared by the server render and
 * hydration. On failure it resolves to `null` (with `error` set) rather than
 * throwing, so a flaky API never turns a printed QR target into a 500.
 */
export function useShopMenu(shopId: string | Ref<string> | ComputedRef<string>) {
  const id = toRef(shopId)
  const { data, pending, error, refresh } = useAsyncData<ShopWithProducts | null>(
    () => `shop-menu:${id.value}`,
    async () => {
      const config = useRuntimeConfig()
      const base = import.meta.server
        ? String((config as { apiInternalBase?: string }).apiInternalBase || '').replace(/\/+$/, '')
        : String(config.public.apiBase || '').replace(/\/+$/, '')
      if (import.meta.server && !base) {
        throw new Error('NUXT_API_INTERNAL_BASE is not set')
      }
      return await $fetch<ShopWithProducts>(
        `${base}/api/shops/${encodeURIComponent(id.value)}/menu`
      )
    },
    { default: () => null }
  )

  const shop = computed(() => data.value ?? null)
  const failed = computed(() => !pending.value && data.value === null && Boolean(error.value))
  return { shop, pending, error, failed, refresh }
}
