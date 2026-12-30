import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import { feeNote, splitLabels } from './invoiceSplitNote'
import { invoiceCosts, type FeePolicy } from './invoiceCost'

/**
 * Pins which fee sentence the seller's tooltip shows, and the numbers in it,
 * to the fee math that decides it: the effective percentage rounded to two
 * decimals, the plateau to double the tier, the ceiling at the cap, and the
 * record rent and network fee alone when the percentage does not cover them.
 * The expected sentences are literals; the English locale supplies the
 * template so the test also catches a changed placeholder.
 */
const USDC = '4zMMC9srt5Ri5X14GAgXhaHii3GnPAEERYPJgZJDncDU'
const EURC = 'HzwqbKZw8HxMN6bF2yFZNrht3c2iXXzpKcFu7uBEDKtr'
const EN = JSON.parse(
  readFileSync(fileURLToPath(new URL('../../i18n/locales/en.json', import.meta.url)), 'utf8')
) as { invoiceSplit: Record<string, string> }

/** Rents and network fees from the devnet browser check. */
const RECEIPT_RENT = 453_200
const INVOICE_RENT = 350_200
const FLAT_USDC = 27_137
const FLAT_EURC = 24_971
/** Per signature; a quote has two. */
const NETWORK_SOL = 5_000
const NETWORK_USDC = 299
const NETWORK_EURC = 275
/** 0.1 SOL and 10 USDC/EURC. */
const SOL_TIER = 100_000_000
const TOKEN_TIER = 10_000_000

function policyWith(below: number, above: number): FeePolicy {
  return {
    feeBpsBelow: below,
    feeBpsAbove: above,
    solTierLamports: SOL_TIER,
    tokenTierBaseUnits: TOKEN_TIER,
    flatUsdcBaseUnits: FLAT_USDC,
    flatEurcBaseUnits: FLAT_EURC,
    usdcMint: USDC,
    eurcMint: EURC,
    networkFeeLamports: NETWORK_SOL,
    networkFeeUsdcBaseUnits: NETWORK_USDC,
    networkFeeEurcBaseUnits: NETWORK_EURC,
    feeMode: 'seller'
  }
}
const TIERED = policyWith(100, 50)
const EQUAL = policyWith(100, 100)

const sol = (amount: number, policy = TIERED) => invoiceCosts({
  policy,
  currency: 'sol',
  amount,
  invoiceRent: INVOICE_RENT,
  receiptRent: RECEIPT_RENT,
  signatures: 2
})
const usdc = (amount: number, policy = TIERED) => invoiceCosts({
  policy,
  currency: 'usdc',
  mint: USDC,
  amount,
  invoiceRent: INVOICE_RENT,
  receiptRent: RECEIPT_RENT,
  signatures: 2
})
const eurc = (amount: number, policy = TIERED) => invoiceCosts({
  policy,
  currency: 'eurc',
  mint: EURC,
  amount,
  invoiceRent: INVOICE_RENT,
  receiptRent: RECEIPT_RENT,
  signatures: 2
})

/** The tooltip sentence exactly as the English locale would print it. */
function line(costs: ReturnType<typeof sol>): string {
  const note = feeNote(costs)
  const key = note.lineKey.replace(/^invoiceSplit\./, '')
  return EN.invoiceSplit[key]!.replace(/\{(\w+)\}/g, (_, name: string) => String(note.params[name]))
}

describe('the invoice tooltip fee line', () => {
  it('shows the single below-tier rate under the boundary, never the top rate', () => {
    // 0.05 SOL: 1% is 0.0005 SOL; the fee field is that less the marker rent.
    const below = sol(50_000_000)
    expect(below.feeBps).toBe(100)
    expect(below.feeIsCapped).toBe(false)
    expect(below.feeIsFloor).toBe(false)
    expect(feeNote(below).lineKey).toBe('invoiceSplit.feeLine')
    expect(line(below)).toBe('Protocol fee: 1.00% of the whole price, 0.0005 SOL.')
    // The printed figure is the seller's whole deduction, as the math says.
    expect(splitLabels(below).fee).toBe('0.0005 SOL')

    // Exactly at the boundary still pays the first tier alone.
    const at = sol(SOL_TIER)
    expect(feeNote(at).lineKey).toBe('invoiceSplit.feeLine')
    expect(line(at)).toBe('Protocol fee: 1.00% of the whole price, 0.001 SOL.')

    // 5 USDC: 1% is 0.05 USDC, above the 0.027735 floor.
    const token = usdc(5_000_000)
    expect(feeNote(token).lineKey).toBe('invoiceSplit.feeLine')
    expect(line(token)).toBe('Protocol fee: 1.00% of the whole price, 0.05 USDC.')

    // Exactly at the token boundary still pays the first band alone, in both
    // token currencies and with their own floor and network figures.
    const tokenAt = usdc(TOKEN_TIER)
    expect(feeNote(tokenAt).lineKey).toBe('invoiceSplit.feeLine')
    expect(line(tokenAt)).toBe('Protocol fee: 1.00% of the whole price, 0.1 USDC.')

    const eurcAt = eurc(TOKEN_TIER)
    expect(feeNote(eurcAt).lineKey).toBe('invoiceSplit.feeLine')
    expect(line(eurcAt)).toBe('Protocol fee: 1.00% of the whole price, 0.1 EURC.')
  })

  it('keeps the boundary fee to double the tier and shows its effective percentage', () => {
    // 0.15 SOL: the fee stays at the boundary's 0.001 SOL; 0.001 / 0.15 is
    // 0.666…%, shown as 0.67%.
    const solPlateau = sol(150_000_000)
    expect(solPlateau.feeIsFloor).toBe(false)
    expect(feeNote(solPlateau).lineKey).toBe('invoiceSplit.feeLine')
    expect(line(solPlateau)).toBe('Protocol fee: 0.67% of the whole price, 0.001 SOL.')

    // 11.25 USDC: the fee stays at 0.1 USDC; 0.1 / 11.25 is 0.888…% -> 0.89%.
    const tokenPlateau = usdc(11_250_000)
    expect(tokenPlateau.fee).toBe(100_000)
    expect(feeNote(tokenPlateau).lineKey).toBe('invoiceSplit.feeLine')
    expect(line(tokenPlateau)).toBe('Protocol fee: 0.89% of the whole price, 0.1 USDC.')

    // Double the tier is still the same fee: 0.5% of the whole price.
    const atDouble = usdc(2 * TOKEN_TIER)
    expect(feeNote(atDouble).lineKey).toBe('invoiceSplit.feeLine')
    expect(line(atDouble)).toBe('Protocol fee: 0.50% of the whole price, 0.1 USDC.')
    const eurcDouble = eurc(2 * TOKEN_TIER)
    expect(line(eurcDouble)).toBe('Protocol fee: 0.50% of the whole price, 0.1 EURC.')
  })

  it('charges only the record rent and network fee under the floor, for SOL and a token', () => {
    // 0.04 SOL: 1% is 0.0004 SOL, below the 0.0004632 costs taken from the price.
    const tiny = sol(40_000_000)
    expect(tiny.feeIsFloor).toBe(true)
    expect(feeNote(tiny).lineKey).toBe('invoiceSplit.costsLine')
    expect(line(tiny)).toBe(
      '0.0004632 SOL is the record rent and the network fee: '
      + 'the permanent on-chain receipt and the signature that recorded it.'
    )
    expect(splitLabels(tiny).fee).toBe('0.0004632 SOL')
    expect(splitLabels(tiny).net).toBe('0.0395368 SOL')

    // 0.1 USDC: the 1% (0.001) is below the floor, 27,137 + 2 × 299.
    const tinyToken = usdc(100_000)
    expect(tinyToken.feeIsFloor).toBe(true)
    expect(feeNote(tinyToken).lineKey).toBe('invoiceSplit.costsLine')
    expect(line(tinyToken)).toBe(
      '0.027735 USDC is the record rent and the network fee: '
      + 'the permanent on-chain receipt and the signature that recorded it.'
    )

    // 0.1 EURC uses the EURC flat and network fee, 24,971 + 2 × 275 = 25,521.
    const tinyEurc = eurc(100_000)
    expect(tinyEurc.feeIsFloor).toBe(true)
    expect(feeNote(tinyEurc).lineKey).toBe('invoiceSplit.costsLine')
    expect(line(tinyEurc)).toBe(
      '0.025521 EURC is the record rent and the network fee: '
      + 'the permanent on-chain receipt and the signature that recorded it.'
    )
    expect(splitLabels(tinyEurc).net).toBe('0.074479 EURC')
  })

  it('shows the costs line at the first price that settles', () => {
    const atFloor = usdc(27_736)
    expect(atFloor.minPayable).toBe(27_736)
    expect(atFloor.fee).toBe(27_735)
    expect(feeNote(atFloor).lineKey).toBe('invoiceSplit.costsLine')
    expect(line(atFloor)).toBe(
      '0.027735 USDC is the record rent and the network fee: '
      + 'the permanent on-chain receipt and the signature that recorded it.'
    )
  })

  it('shows only the whole-price rate above the boundary, never the other band', () => {
    // 0.2 SOL: 0.5% of the whole 0.2 SOL is 0.001 SOL.
    const above = sol(200_000_000)
    expect(above.feeIsCapped).toBe(false)
    expect(feeNote(above).lineKey).toBe('invoiceSplit.feeLine')
    expect(line(above)).toBe(
      'Protocol fee: 0.50% of the whole price, 0.001 SOL.'
    )
    expect(splitLabels(above).fee).toBe('0.001 SOL')

    // 20 USDC: 0.5% of the whole 20 USDC is 0.1 USDC.
    const token = usdc(20_000_000)
    expect(feeNote(token).lineKey).toBe('invoiceSplit.feeLine')
    expect(line(token)).toBe(
      'Protocol fee: 0.50% of the whole price, 0.1 USDC.'
    )
    // 100 USDC: 0.5% of the whole 100 USDC is 0.5 USDC.
    expect(splitLabels(usdc(100_000_000)).fee).toBe('0.5 USDC')

    // 20 EURC uses the same token boundary and the EURC symbol.
    const eurcToken = eurc(20_000_000)
    expect(feeNote(eurcToken).lineKey).toBe('invoiceSplit.feeLine')
    expect(line(eurcToken)).toBe(
      'Protocol fee: 0.50% of the whole price, 0.1 EURC.'
    )
  })

  it('names the ceiling and the band rate at the cap, for SOL and for a token', () => {
    // 25 SOL: 0.5% of the whole price would be 0.125 SOL; the ceiling charges
    // 0.1 plus the marker rent the seller pays beside it, 0.1004532 SOL in all.
    const big = sol(25_000_000_000)
    expect(big.feeIsCapped).toBe(true)
    expect(feeNote(big).lineKey).toBe('invoiceSplit.feeCapLine')
    expect(line(big)).toBe(
      'Protocol fee: 0.1004532 SOL — the maximum. '
      + '0.50% of a price this size would come to more than 0.1004532 SOL.'
    )
    expect(splitLabels(big).fee).toBe('0.1004532 SOL')
    expect(splitLabels(big).max).toBe('0.1004532 SOL')

    // 2,001 USDC: 0.5% of the whole price would be 10.005 USDC; the ceiling is 10.
    const bigToken = usdc(2_001_000_000)
    expect(bigToken.feeIsCapped).toBe(true)
    expect(feeNote(bigToken).lineKey).toBe('invoiceSplit.feeCapLine')
    expect(line(bigToken)).toBe(
      'Protocol fee: 10 USDC — the maximum. '
      + '0.50% of a price this size would come to more than 10 USDC.'
    )

    // 2,001 EURC has the same ceiling in EURC.
    const bigEurc = eurc(2_001_000_000)
    expect(bigEurc.feeIsCapped).toBe(true)
    expect(feeNote(bigEurc).lineKey).toBe('invoiceSplit.feeCapLine')
    expect(line(bigEurc)).toBe(
      'Protocol fee: 10 EURC — the maximum. '
      + '0.50% of a price this size would come to more than 10 EURC.'
    )
  })

  it('uses one rate when the tiers are equal, even above the boundary or at the cap', () => {
    // Equal tiers: 0.2 SOL at 1% is 0.002 SOL, and no two-rate wording.
    const solFlat = sol(200_000_000, EQUAL)
    expect(feeNote(solFlat).lineKey).toBe('invoiceSplit.feeLine')
    expect(line(solFlat)).toBe('Protocol fee: 1.00% of the whole price, 0.002 SOL.')

    const tokenFlat = usdc(20_000_000, EQUAL)
    expect(feeNote(tokenFlat).lineKey).toBe('invoiceSplit.feeLine')
    expect(line(tokenFlat)).toBe('Protocol fee: 1.00% of the whole price, 0.2 USDC.')

    // Capped with equal tiers: the single-rate cap sentence, no tier wording.
    const solCap = sol(100_000_000_000, EQUAL)
    expect(solCap.feeIsCapped).toBe(true)
    expect(feeNote(solCap).lineKey).toBe('invoiceSplit.feeCapLine')
    expect(line(solCap)).toBe(
      'Protocol fee: 0.1004532 SOL — the maximum. '
      + '1.00% of a price this size would come to more than 0.1004532 SOL.'
    )

    const tokenCap = usdc(2_000_000_000, EQUAL)
    expect(tokenCap.feeIsCapped).toBe(true)
    expect(feeNote(tokenCap).lineKey).toBe('invoiceSplit.feeCapLine')
    expect(line(tokenCap)).toBe(
      'Protocol fee: 10 USDC — the maximum. '
      + '1.00% of a price this size would come to more than 10 USDC.'
    )
  })
})
