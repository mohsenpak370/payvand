import { fetchShopMenu } from '../../../utils/shopMenu'
import { renderShopCard, staticCardBytes } from '../../../utils/ogCard'

export default defineEventHandler(async (event) => {
  setHeader(event, 'Content-Type', 'image/png')
  setHeader(event, 'Cache-Control', 'public, max-age=0, s-maxage=3600, stale-while-revalidate=86400')

  let id = getRouterParam(event, 'id') || ''
  if (!id) {
    const m = getRequestURL(event).pathname.match(/\/og\/shop\/(.+?)\.png$/)
    id = m ? (m[1] ?? '') : ''
  }
  id = decodeURIComponent(id).replace(/\.png$/, '')
  try {
    const shop = await fetchShopMenu(id)
    const png = await renderShopCard({
      name: shop.name,
      description: shop.description,
      currency: shop.currency,
      productCount: shop.products?.length ?? 0
    })
    return png
  } catch (e) {
    console.error('[og] render failed:', (e as { message?: string })?.message || e)
    return await staticCardBytes()
  }
})
