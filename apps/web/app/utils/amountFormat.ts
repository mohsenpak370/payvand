/**
 * Format a number for display with at most two decimal places.
 *
 * Whole numbers stay whole. Any fraction is rounded to the nearest hundredth
 * and always shows two digits, so `539.098481` reads `539.10`.
 *
 * This is for display only. Keep exact formatters for editable fields and
 * base-unit values that must round-trip without losing precision.
 */
export function formatRoundedAmount(value: number): string {
  if (!Number.isFinite(value)) return '—'
  if (Number.isInteger(value)) return String(value)

  const rounded = Math.round((Math.abs(value) + Number.EPSILON) * 100) / 100
  const text = rounded.toFixed(2)
  return value < 0 && rounded !== 0 ? `-${text}` : text
}
