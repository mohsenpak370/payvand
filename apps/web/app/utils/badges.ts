export type BadgeRarity = 'common' | 'uncommon' | 'rare' | 'legendary'

/**
 * Hand-drawn badge art, one file per badge key under `public/badges/`. A badge
 * without art yet keeps its check icon.
 */
export const BADGE_ART: Partial<Record<string, string>> = {
  wallet_ready: '/badges/wallet-ready.svg',
  open_for_business: '/badges/open-for-business.svg',
  menu_ready: '/badges/menu-ready.svg',
  code_maker: '/badges/code-maker.svg',
  first_payment: '/badges/first-payment.svg',
  regular_payer: '/badges/regular-payer.svg',
  hundred_payer: '/badges/hundred-payer.svg',
  thousand_payer: '/badges/thousand-payer.svg',
  first_sale: '/badges/first-sale.svg',
  busy_counter: '/badges/busy-counter.svg',
  refund_given: '/badges/refund-given.svg',
  early_adopter: '/badges/early-adopter.svg'
}

/** Each badge's collectible tier. Unknown keys fall back to common. */
const BADGE_RARITY: Record<string, BadgeRarity> = {
  wallet_ready: 'common',
  open_for_business: 'common',
  menu_ready: 'common',
  code_maker: 'common',
  first_payment: 'common',
  first_sale: 'common',
  refund_given: 'uncommon',
  regular_payer: 'uncommon',
  busy_counter: 'rare',
  hundred_payer: 'rare',
  early_adopter: 'rare',
  thousand_payer: 'legendary'
}

export function badgeRarity(key: string): BadgeRarity {
  return BADGE_RARITY[key] ?? 'common'
}
