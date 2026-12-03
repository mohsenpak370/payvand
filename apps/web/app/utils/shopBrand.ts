/**
 * A shop's own colour and initials, read off its id and name so they stay the
 * same on every visit and need no field to store. They make a menu feel like the
 * shop rather than like a checkout — and they are the plate that stands in for a
 * picture the shop has none of, or one whose link no longer loads.
 */
const SHOP_TINTS = [
  'from-violet-500 to-fuchsia-500',
  'from-sky-500 to-cyan-400',
  'from-amber-500 to-orange-500',
  'from-emerald-500 to-teal-500',
  'from-rose-500 to-pink-500'
]

/** The same seed is always the same tint. */
export function shopTint(seed: string): string {
  let hash = 0
  for (const char of seed) hash = (hash * 31 + char.charCodeAt(0)) % 9973
  return SHOP_TINTS[hash % SHOP_TINTS.length]!
}

/** One or two initials of a name, for the plate that stands in for a picture. */
export function shopInitials(name: string): string {
  const words = name.trim().split(/\s+/).filter(Boolean)
  return (words.slice(0, 2).map(word => word[0]).join('') || '·').toUpperCase()
}
