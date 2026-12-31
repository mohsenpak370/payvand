import type { KidsCurrency } from '#shared/kids'
import type { FaucetClaim } from './useFaucet'
import { kidsAirdropReceived, markKidsAirdropReceived } from '~/utils/kidsProfile'
import { apiErrorCode } from '~/utils/apiError'
import { httpStatus } from '~/utils/httpStatus'

/**
 * A child's one airdrop: 10 of the coin they picked, sent to the browser wallet by
 * the faucet the rest of the app uses. The mark on this device is what makes it
 * one per child; the API only knows wallets, and a new one is free to make.
 */
export function useKidsAirdrop() {
  const base = useRuntimeConfig().public.apiBase
  const received = ref(false)
  const claiming = ref(false)
  const failure = ref('')

  /** Reads the device's mark. Call it once mounted: the server has no storage. */
  function load(): void {
    received.value = kidsAirdropReceived()
  }

  function markReceived(): void {
    markKidsAirdropReceived()
    received.value = true
  }

  /** True when this call sent the money. */
  async function claim(wallet: string, currency: KidsCurrency): Promise<boolean> {
    load()
    if (claiming.value || received.value) return false
    claiming.value = true
    failure.value = ''
    try {
      // No session token, even when an adult is signed in on this browser.
      await $fetch<FaucetClaim>(`${base}/api/faucet`, { method: 'POST', body: { wallet, currency } })
      markReceived()
      return true
    } catch (error) {
      // The wallet already has it: an earlier answer was lost on the way here.
      if (httpStatus(error) === 409) markReceived()
      else if (apiErrorCode(error) === 'kids_daily_limit') failure.value = appT('kids.airdrop.dailyLimit')
      else if (httpStatus(error) === 429) failure.value = appT('kids.airdrop.tooMany')
      else failure.value = appT('kids.airdrop.error')
      return false
    } finally {
      claiming.value = false
    }
  }

  return { received, claiming, failure, load, claim }
}
