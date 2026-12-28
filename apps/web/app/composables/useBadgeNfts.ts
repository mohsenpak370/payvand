import { patchAccountCache, peekAccountCache, readThroughAccountCache } from '~/utils/accountCache'
import { apiErrorMessage } from '~/utils/apiError'

const NFT_CACHE = 'badge-nfts'

/** The NFT of one badge, by the address of its mint. */
export interface BadgeNft {
  badge: string
  mint: string
}

export interface BadgeNftStatus {
  /** Whether this deployment hands out badge NFTs at all. */
  available: boolean
  wallet_linked: boolean
  cluster: string
  claimed: BadgeNft[]
}

/**
 * The NFTs of the account's badges. The API mints them and pays for it, into
 * the wallet the account linked, so nothing here asks a wallet to sign.
 */
export function useBadgeNfts() {
  const base = useRuntimeConfig().public.apiBase as string
  const { t } = useI18n()
  const kept = () => peekAccountCache<BadgeNftStatus>(NFT_CACHE) ?? null
  const status = ref<BadgeNftStatus | null>(kept())
  const claiming = ref(false)
  const failure = ref('')

  /** A failed read keeps what is shown: the badge itself does not need it. */
  async function load() {
    try {
      await readThroughAccountCache(NFT_CACHE, () =>
        $fetch<BadgeNftStatus>(`${base}/api/me/badge-nfts`, { headers: authHeaders() })
      )
      // The kept copy, not the answer: a claim made during the read is in it.
      status.value = kept()
    } catch {
      // The claim simply does not show, or shows what was known before.
    }
  }

  async function claim(badge: string) {
    if (claiming.value) return
    claiming.value = true
    failure.value = ''
    try {
      const nft = await $fetch<BadgeNft>(`${base}/api/me/badge-nfts/${badge}`, {
        method: 'POST',
        headers: authHeaders()
      })
      patchAccountCache<BadgeNftStatus>(NFT_CACHE, known => ({
        ...known,
        claimed: [...known.claimed.filter(one => one.badge !== nft.badge), nft]
      }))
      status.value = kept()
    } catch (error) {
      failure.value = apiErrorMessage(error, t('profile.progress.nft.error'))
    } finally {
      claiming.value = false
    }
  }

  onMounted(load)

  return { status, claiming, failure, claim }
}
