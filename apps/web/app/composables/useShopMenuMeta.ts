// Per-shop metadata for unfurling a shared menu link. Built from the
// prefetched menu; a failed prefetch degrades to the generic shop title, never
// a 500.
import type { ShopWithProducts } from '~/composables/useShop'

function collapse(text: string): string {
  return text.replace(/\s+/g, ' ').trim()
}

export function useShopMenuMeta(
  shopId: Readonly<Ref<string>>,
  shop: Readonly<Ref<ShopWithProducts | null>>
) {
  const { t } = useI18n()
  const siteUrl = String(useRuntimeConfig().public.siteUrl ?? '').replace(/\/+$/, '')

  const shopName = computed(() => shop.value?.name?.trim() || '')
  const title = computed(() =>
    shopName.value ? `${shopName.value} · Payvand` : t('shopMenu.metaTitle')
  )
  const description = computed(() => {
    const raw = collapse(shop.value?.description ?? '')
    if (raw) return raw.length > 160 ? `${raw.slice(0, 159)}…` : raw
    return t('shopMenu.metaDescription', { shop: shopName.value || t('shopMenu.metaTitle') })
  })
  const ogImage = computed(() => `${siteUrl}/og/shop/${encodeURIComponent(shopId.value)}.png`)

  useHead({
    meta: [{ name: 'robots', content: 'noindex, follow' }]
  })

  useSeoMeta({
    title,
    description,
    ogTitle: title,
    ogDescription: description,
    ogImage,
    ogImageAlt: description,
    ogImageWidth: 1200,
    ogImageHeight: 630,
    ogImageType: 'image/png',
    ogType: 'website',
    ogSiteName: 'Payvand',
    twitterCard: 'summary_large_image',
    twitterTitle: title,
    twitterDescription: description,
    twitterImage: ogImage
  })
}
