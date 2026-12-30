export type BadgeRarity = 'common' | 'uncommon' | 'rare' | 'legendary'

/**
 * Hand-drawn badge art, one file per badge key under `public/badges/`. A badge
 * without art yet keeps its check icon.
 */
export const BADGE_ART: Partial<Record<string, string>> = {
  wallet_ready: '/badges/wallet-ready.svg',
  open_for_business: '/badges/open-for-business.svg',
  menu_ready: '/badges/menu-ready.svg',
  shop_designer: '/badges/shop-designer.svg',
  code_maker: '/badges/code-maker.svg',
  first_payment: '/badges/first-payment.svg',
  regular_payer: '/badges/regular-payer.svg',
  hundred_payer: '/badges/hundred-payer.svg',
  thousand_payer: '/badges/thousand-payer.svg',
  first_sale: '/badges/first-sale.svg',
  busy_counter: '/badges/busy-counter.svg',
  refund_given: '/badges/refund-given.svg',
  full_shelf: '/badges/full-shelf.svg',
  hundred_sales: '/badges/hundred-sales.svg',
  thousand_sales: '/badges/thousand-sales.svg',
  allowance_set: '/badges/allowance-set.svg',
  airdrop_received: '/badges/airdrop-received.svg',
  first_lesson: '/badges/first-lesson.svg',
  keen_reader: '/badges/keen-reader.svg',
  learn_graduate: '/badges/learn-graduate.svg',
  fine_print: '/badges/fine-print.svg',
  early_adopter: '/badges/early-adopter.svg'
}

/** Each badge's collectible tier. Unknown keys fall back to common. */
const BADGE_RARITY: Record<string, BadgeRarity> = {
  wallet_ready: 'common',
  open_for_business: 'common',
  menu_ready: 'common',
  shop_designer: 'common',
  code_maker: 'common',
  first_payment: 'common',
  first_sale: 'common',
  allowance_set: 'common',
  airdrop_received: 'common',
  first_lesson: 'common',
  fine_print: 'common',
  refund_given: 'uncommon',
  full_shelf: 'uncommon',
  keen_reader: 'uncommon',
  regular_payer: 'uncommon',
  busy_counter: 'rare',
  hundred_payer: 'rare',
  hundred_sales: 'rare',
  learn_graduate: 'rare',
  early_adopter: 'rare',
  thousand_payer: 'legendary',
  thousand_sales: 'legendary'
}

export function badgeRarity(key: string): BadgeRarity {
  return BADGE_RARITY[key] ?? 'common'
}

/** The sections the progress page shows, in display order. */
export const BADGE_GROUPS = ['account', 'shop', 'paying', 'selling', 'learning'] as const
export type BadgeGroup = typeof BADGE_GROUPS[number]

/** The group each badge shows under. Unknown keys fall back to account. */
const BADGE_GROUP: Record<string, BadgeGroup> = {
  wallet_ready: 'account',
  allowance_set: 'account',
  airdrop_received: 'account',
  early_adopter: 'account',
  open_for_business: 'shop',
  menu_ready: 'shop',
  full_shelf: 'shop',
  shop_designer: 'shop',
  code_maker: 'shop',
  first_payment: 'paying',
  regular_payer: 'paying',
  hundred_payer: 'paying',
  thousand_payer: 'paying',
  first_sale: 'selling',
  busy_counter: 'selling',
  hundred_sales: 'selling',
  thousand_sales: 'selling',
  refund_given: 'selling',
  first_lesson: 'learning',
  keen_reader: 'learning',
  learn_graduate: 'learning',
  fine_print: 'learning'
}

export function badgeGroup(key: string): BadgeGroup {
  return BADGE_GROUP[key] ?? 'account'
}

/** A page where a badge can be earned, and the locale key of its button. */
export interface BadgeAction {
  to: string
  labelKey: string
}

const LINK_WALLET: BadgeAction = { to: '/profile', labelKey: 'profile.progress.actions.linkWallet' }
const SHOPS: BadgeAction = { to: '/shops', labelKey: 'profile.progress.actions.shops' }
const PAY: BadgeAction = { to: '/scan', labelKey: 'profile.progress.actions.pay' }
const SELL: BadgeAction = { to: '/payment', labelKey: 'profile.progress.actions.sell' }
const LEARN: BadgeAction = { to: '/learn', labelKey: 'profile.progress.actions.learn' }

/**
 * Where to go for a badge that is not earned yet. Products, designs, codes and
 * refunds all live inside a shop, so those start at the list of shops. A badge
 * nothing can be done about, such as the early adopter's, has no entry.
 */
const BADGE_ACTIONS: Record<string, BadgeAction[]> = {
  wallet_ready: [LINK_WALLET],
  open_for_business: [SHOPS],
  menu_ready: [SHOPS],
  full_shelf: [SHOPS],
  shop_designer: [SHOPS],
  code_maker: [SHOPS],
  refund_given: [SHOPS],
  first_payment: [PAY],
  regular_payer: [PAY],
  hundred_payer: [PAY],
  thousand_payer: [PAY],
  first_sale: [SELL],
  busy_counter: [SELL],
  hundred_sales: [SELL],
  thousand_sales: [SELL],
  allowance_set: [{ to: '/budget', labelKey: 'profile.progress.actions.allowance' }],
  airdrop_received: [{ to: '/start', labelKey: 'profile.progress.actions.airdrop' }],
  first_lesson: [LEARN],
  keen_reader: [LEARN],
  learn_graduate: [LEARN],
  fine_print: [
    { to: '/terms', labelKey: 'profile.progress.actions.terms' },
    { to: '/privacy', labelKey: 'profile.progress.actions.privacy' }
  ]
}

export function badgeActions(key: string): BadgeAction[] {
  return BADGE_ACTIONS[key] ?? []
}
