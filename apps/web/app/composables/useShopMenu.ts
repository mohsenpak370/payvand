// The shop menu is read twice: once on the server (so crawlers and the OG
// image route see real data) and, if that fails, again in the browser, where
// the public API base is configured. A missing or wrong NUXT_API_INTERNAL_BASE
// therefore degrades to a client fetch instead of dead-ending every /s/ link.
import { apiErrorMessage } from '~/composables/useAuth'

export function useShopMenu(shopId: string | Ref<string> | ComputedRef<string>) {
  const id = toRef(shopId)
  // Kept in Nuxt's SSR-safe state so the server's failure reason survives
  // hydration instead of being collapsed into a generic 500 by useAsyncData.
  const failureReason = useState<string>(`shop-menu-error:${id.value}`, () => '')

  const { data, pending, error, refresh } = useAsyncData<ShopWithProducts | null>(
    () => `shop-menu:${id.value}`,
    async () => {
      const config = useRuntimeConfig()
      const server = import.meta.server
      const base = server
        ? String((config as { apiInternalBase?: string }).apiInternalBase || '').replace(/\/+$/, '')
        : String(config.public.apiBase || '').replace(/\/+$/, '')
      if (server && !base) {
        const msg = 'NUXT_API_INTERNAL_BASE is not set'
        failureReason.value = msg
        throw new Error(msg)
      }
      try {
        const result = await $fetch<ShopWithProducts>(
          `${base}/api/shops/${encodeURIComponent(id.value)}/menu`
        )
        failureReason.value = ''
        return result
      } catch (err) {
        failureReason.value = apiErrorMessage(err, 'Could not load this shop.')
        throw err
      }
    },
    { default: () => null }
  )

  const shop = computed(() => data.value ?? null)
  const failed = computed(
    () => !pending.value && data.value === null && (Boolean(error.value) || Boolean(failureReason.value))
  )

  // The server path failed (most often because NUXT_API_INTERNAL_BASE is
  // missing or wrong). The browser has the public API base, so retry once
  // after hydration instead of leaving the failure card up forever.
  if (import.meta.client) {
    let retried = false
    onMounted(() => {
      if (retried) return
      if (shop.value) return
      if (!error.value && !failureReason.value) return
      retried = true
      void refresh().then(() => {
        if (data.value) failureReason.value = ''
      })
    })
  }

  return { shop, pending, error, failed, failureReason, refresh }
}
