/**
 * The rent-exempt rule a wallet's *final* balance has to keep.
 *
 * Solana refuses a transaction that leaves an account holding more than zero and
 * less than the rent-exempt minimum, and the refusal reaches the buyer as a bare
 * simulation error with nothing to act on. The checkout asks this question
 * before the wallet is asked to sign instead.
 *
 * `spent` is what the wallet is actually out of pocket: the price, plus on the
 * self-paid fallback the one network fee nothing refunds. It is deliberately not
 * the peak that fallback has to front — the program refunds both record rents
 * and the signature inside the same instruction, so only the fee stays gone
 * (`docs/payment-costs.md`, "The money, per path").
 */

/**
 * How much more SOL the wallet would need to end rent-exempt, or `null` when it
 * ends somewhere the cluster accepts.
 *
 * `null` for an unknown minimum as well: a check that cannot judge must not
 * refuse a payment the chain would take.
 */
export function unrentableShortfall(
  held: number,
  spent: number,
  minimum: number | null
): number | null {
  if (minimum === null || minimum <= 0) return null
  const final = held - spent
  // Zero is a valid end — a system account may be purged for being empty. Above
  // zero, anything under the minimum is refused.
  if (final <= 0 || final >= minimum) return null
  return minimum - final
}

/**
 * The one signature the self-paid fallback pays, taken from a quote made for the
 * relayer's two. The fallback's fee is already inside `sponsorshipFee` as a
 * floor, so half of it is what that single signature costs.
 */
export function oneSignatureFee(sponsorshipFee: number): number {
  return Math.round(sponsorshipFee / 2)
}
