import { describe, expect, it } from 'vitest'
import { oneSignatureFee, unrentableShortfall } from './walletBalance'

/** Devnet's rent-exempt minimum for a zero-data account, in lamports. */
const MINIMUM = 890_880

/**
 * The rule the checkout refuses on: a wallet may end at zero, and it may end at
 * or above the rent-exempt minimum — anything strictly between is a settle the
 * cluster rejects after the buyer signed.
 */
describe('unrentableShortfall', () => {
  it('accepts a wallet that ends empty', () => {
    expect(unrentableShortfall(MINIMUM, MINIMUM, MINIMUM)).toBeNull()
    expect(unrentableShortfall(1_000, 1_000, MINIMUM)).toBeNull()
  })

  it('names one lamport of shortfall when it is one below the minimum', () => {
    expect(unrentableShortfall(MINIMUM - 1, 0, MINIMUM)).toBe(1)
    expect(unrentableShortfall(10_000_000, 10_000_000 - (MINIMUM - 1), MINIMUM)).toBe(1)
  })

  it('accepts a wallet that ends exactly at the minimum', () => {
    expect(unrentableShortfall(MINIMUM, 0, MINIMUM)).toBeNull()
  })

  it('accepts a wallet that ends above it', () => {
    expect(unrentableShortfall(MINIMUM + 1, 0, MINIMUM)).toBeNull()
    expect(unrentableShortfall(10 * MINIMUM, 0, MINIMUM)).toBeNull()
  })

  it('leaves a wallet that cannot afford the payment to the affordability check', () => {
    // Spending more than is held is a different refusal, with its own message.
    expect(unrentableShortfall(1_000, 5_000, MINIMUM)).toBeNull()
  })

  it('skips the check when the minimum is unknown or zero', () => {
    expect(unrentableShortfall(1_000, 0, null)).toBeNull()
    expect(unrentableShortfall(1_000, 0, 0)).toBeNull()
  })
})

describe('oneSignatureFee', () => {
  it('halves a quote made for the relayer and the buyer', () => {
    expect(oneSignatureFee(10_000)).toBe(5_000)
  })

  it('keeps the base fee when the quote is odd', () => {
    expect(oneSignatureFee(10_001)).toBe(5_001)
  })
})
