import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import { feeNote, splitLabels } from './invoiceSplitNote'
import { invoiceCosts, type FeePolicy } from './invoiceCost'

/**
 * Pins which fee sentence the seller's tooltip shows, and the numbers in it,
 * to the fee math that decides it: a single rate below the tier, two rates
 * above it, the ceiling at the cap, and one rate when both tiers are equal.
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
    expect(line(below)).toBe('Protocol fee: 1% of the price, 0.0005 SOL.')
    // The printed figure is the seller's whole deduction, as the math says.
    expect(splitLabels(below).fee).toBe('0.0005 SOL')

    // Exactly at the boundary still pays the first tier alone.
    const at = sol(SOL_TIER)
    expect(feeNote(at).lineKey).toBe('invoiceSplit.feeLine')
    expect(line(at)).toBe('Protocol fee: 1% of the price, 0.001 SOL.')

    // 5 USDC: 1% is 0.05 USDC, above the 0.027735 floor.
    const token = usdc(5_000_000)
    expect(feeNote(token).lineKey).toBe('invoiceSplit.feeLine')
    expect(line(token)).toBe('Protocol fee: 1% of the price, 0.05 USDC.')
  })

  it('charges only the record rent and network fee under the floor, for SOL and a token', () => {
    // 0.04 SOL: 1% is 0.0004 SOL, below the 0.0004632 costs taken from the price.
    const tiny = sol(40_000_000)
    expect(tiny.feeIsFloor).toBe(true)
    expect(feeNote(tiny).lineKey).toBe('invoiceSplit.feeNoneLine')
    expect(line(tiny)).toBe(
      'No protocol fee on this payment: the percentage does not cover the record’s rent '
      + 'and the network fee, so only those, 0.0004632 SOL, are taken from the price.'
    )
    expect(splitLabels(tiny).fee).toBe('0.0004632 SOL')
    expect(splitLabels(tiny).net).toBe('0.0395368 SOL')

    // 0.1 USDC: the 1% (0.001) is below the floor, 27,137 + 2 × 299.
    const tinyToken = usdc(100_000)
    expect(tinyToken.feeIsFloor).toBe(true)
    expect(feeNote(tinyToken).lineKey).toBe('invoiceSplit.feeFloorLine')
    expect(line(tinyToken)).toBe(
      'No protocol fee on this payment: 0.027735 USDC, the record’s rent and the network fee, '
      + 'is all that is taken.'
    )

    // 0.1 EURC uses the EURC flat and network fee, 24,971 + 2 × 275 = 25,521.
    const tinyEurc = eurc(100_000)
    expect(tinyEurc.feeIsFloor).toBe(true)
    expect(feeNote(tinyEurc).lineKey).toBe('invoiceSplit.feeFloorLine')
    expect(line(tinyEurc)).toBe(
      'No protocol fee on this payment: 0.025521 EURC, the record’s rent and the network fee, '
      + 'is all that is taken.'
    )
    expect(splitLabels(tinyEurc).net).toBe('0.074479 EURC')
  })

  it('shows both tier rates above the boundary, with the tier amount in the invoice currency', () => {
    // 0.2 SOL: 1% of 0.1 plus 0.5% of 0.1 is 0.0015 SOL.
    const above = sol(200_000_000)
    expect(above.feeIsCapped).toBe(false)
    expect(feeNote(above).lineKey).toBe('invoiceSplit.feeTierLine')
    expect(line(above))
      .toBe('Protocol fee: 1% on the first 0.1 SOL, 0.5% above that, 0.0015 SOL.')
    expect(splitLabels(above).fee).toBe('0.0015 SOL')

    // 20 USDC: 1% of 10 plus 0.5% of 10 is 0.15 USDC.
    const token = usdc(20_000_000)
    expect(feeNote(token).lineKey).toBe('invoiceSplit.feeTierLine')
    expect(line(token))
      .toBe('Protocol fee: 1% on the first 10 USDC, 0.5% above that, 0.15 USDC.')
  })

  it('names the ceiling and both rates at the cap, for SOL and for a token', () => {
    // 25 SOL: the tiered fee would be 0.1255 SOL; the ceiling charges 0.1 plus
    // the marker rent the seller pays beside it, 0.1004532 SOL in all.
    const big = sol(25_000_000_000)
    expect(big.feeIsCapped).toBe(true)
    expect(feeNote(big).lineKey).toBe('invoiceSplit.feeTierCapLine')
    expect(line(big)).toBe(
      'Protocol fee: 0.1004532 SOL — the maximum. '
      + 'A tiered fee (1% on the first 0.1 SOL, 0.5% above that) would come to more than 0.1004532 SOL.'
    )
    expect(splitLabels(big).fee).toBe('0.1004532 SOL')
    expect(splitLabels(big).max).toBe('0.1004532 SOL')

    // 2,000 USDC: the tiered fee would be 10.05 USDC; the ceiling is 10.
    const bigToken = usdc(2_000_000_000)
    expect(bigToken.feeIsCapped).toBe(true)
    expect(feeNote(bigToken).lineKey).toBe('invoiceSplit.feeTierCapLine')
    expect(line(bigToken)).toBe(
      'Protocol fee: 10 USDC — the maximum. '
      + 'A tiered fee (1% on the first 10 USDC, 0.5% above that) would come to more than 10 USDC.'
    )

    // 2,000 EURC has the same ceiling in EURC.
    const bigEurc = eurc(2_000_000_000)
    expect(bigEurc.feeIsCapped).toBe(true)
    expect(feeNote(bigEurc).lineKey).toBe('invoiceSplit.feeTierCapLine')
    expect(line(bigEurc)).toBe(
      'Protocol fee: 10 EURC — the maximum. '
      + 'A tiered fee (1% on the first 10 EURC, 0.5% above that) would come to more than 10 EURC.'
    )
  })

  it('uses one rate when the tiers are equal, even above the boundary or at the cap', () => {
    // Equal tiers: 0.2 SOL at 1% is 0.002 SOL, and no two-rate wording.
    const solFlat = sol(200_000_000, EQUAL)
    expect(feeNote(solFlat).lineKey).toBe('invoiceSplit.feeLine')
    expect(line(solFlat)).toBe('Protocol fee: 1% of the price, 0.002 SOL.')

    const tokenFlat = usdc(20_000_000, EQUAL)
    expect(feeNote(tokenFlat).lineKey).toBe('invoiceSplit.feeLine')
    expect(line(tokenFlat)).toBe('Protocol fee: 1% of the price, 0.2 USDC.')

    // Capped with equal tiers: the single-rate cap sentence, no tier wording.
    const solCap = sol(100_000_000_000, EQUAL)
    expect(solCap.feeIsCapped).toBe(true)
    expect(feeNote(solCap).lineKey).toBe('invoiceSplit.feeCapLine')
    expect(line(solCap)).toBe(
      'Protocol fee: 0.1004532 SOL — the maximum. '
      + '1% of a price this size would come to more than 0.1004532 SOL.'
    )

    const tokenCap = usdc(2_000_000_000, EQUAL)
    expect(tokenCap.feeIsCapped).toBe(true)
    expect(feeNote(tokenCap).lineKey).toBe('invoiceSplit.feeCapLine')
    expect(line(tokenCap)).toBe(
      'Protocol fee: 10 USDC — the maximum. '
      + '1% of a price this size would come to more than 10 USDC.'
    )
  })
})
