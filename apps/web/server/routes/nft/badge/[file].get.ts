import { badgeNftMetadata } from '../../../utils/badgeNft'

/**
 * `/nft/badge/<key>.json`, the address written into every badge NFT. It must
 * keep answering for as long as those tokens exist. Wallets and explorers read
 * it from their own pages, so any origin may.
 */
export default defineEventHandler((event) => {
  const key = (getRouterParam(event, 'file') ?? '').replace(/\.json$/, '')
  const metadata = badgeNftMetadata(key, String(useRuntimeConfig().public.siteUrl ?? ''))
  if (!metadata) throw createError({ statusCode: 404, statusMessage: 'No such badge' })
  setResponseHeader(event, 'access-control-allow-origin', '*')
  setResponseHeader(event, 'cache-control', 'public, max-age=3600, s-maxage=86400')
  return metadata
})
