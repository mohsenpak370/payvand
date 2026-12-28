/**
 * What a badge's NFT says about itself. The token on chain holds only its name
 * and the address of this document; wallets read the picture and the words here.
 *
 * The names are the English ones the token was minted with. A test keeps them
 * equal to `i18n/locales/en.json` and to the badges the app knows.
 */
export const BADGE_NFT_NAMES: Record<string, string> = {
  wallet_ready: 'Wallet ready',
  open_for_business: 'Open for business',
  menu_ready: 'Menu ready',
  shop_designer: 'Shop designer',
  code_maker: 'Code maker',
  first_payment: 'First payment',
  regular_payer: 'Regular payer',
  hundred_payer: 'Hundred payments',
  thousand_payer: 'Thousand payments',
  first_sale: 'First sale',
  busy_counter: 'Busy counter',
  refund_given: 'Refund given',
  full_shelf: 'Full shelf',
  hundred_sales: 'Hundred sales',
  thousand_sales: 'Thousand sales',
  allowance_set: 'Allowance set',
  airdrop_received: 'Airdrop received',
  first_lesson: 'First lesson',
  keen_reader: 'Keen reader',
  learn_graduate: 'Learn graduate',
  fine_print: 'Fine print',
  early_adopter: 'Early adopter'
}

export function badgeNftMetadata(key: string, siteUrl: string) {
  if (!Object.hasOwn(BADGE_NFT_NAMES, key)) return null
  const name = BADGE_NFT_NAMES[key]!
  const site = siteUrl.replace(/\/+$/, '')
  const image = `${site}/badges/nft/${key.replaceAll('_', '-')}.png`
  return {
    name,
    symbol: 'PAYVAND',
    description: `The "${name}" badge, earned by using Payvand. A keepsake only: it has no money value and cannot be sold or moved to another wallet.`,
    image,
    external_url: site,
    attributes: [{ trait_type: 'Transferable', value: 'No' }],
    properties: { category: 'image', files: [{ uri: image, type: 'image/png' }] }
  }
}
