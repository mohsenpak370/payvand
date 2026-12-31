/** What the staking lab shows of a validator. */
export interface KidsValidator {
  address: string
  /** Whole SOL staked with it. */
  stake: number
  /** The percent of the rewards it keeps. */
  commission: number
}

/**
 * A few real validators worth comparing: the biggest ones and the ones that keep
 * the least. Devnet's biggest keep 95% or more, so size alone would show a list
 * with nothing to choose between.
 */
export function pickKidsValidators(
  current: readonly { votePubkey: string, activatedStake: bigint | number, commission: number }[],
  each = 3
): KidsValidator[] {
  const all = current.map(entry => ({
    address: entry.votePubkey,
    stake: Math.round(Number(entry.activatedStake) / 1_000_000_000),
    commission: entry.commission
  })).sort((a, b) => b.stake - a.stake)
  const biggest = all.slice(0, each)
  const cheapest = all.slice(each).sort((a, b) => a.commission - b.commission).slice(0, each)
  return [...biggest, ...cheapest].sort((a, b) => b.stake - a.stake)
}
