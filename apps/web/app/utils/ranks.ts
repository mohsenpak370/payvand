/**
 * The insignia of each level, one file per level key under `public/ranks/`. The
 * API names levels by key; the name a person reads is the locale files'
 * `profile.progress.levels`.
 */
const RANKS = ['newcomer', 'starter', 'regular', 'pro', 'veteran', 'champion', 'legend']

/** The level's insignia, or nothing for a level this build does not know. */
export function rankArt(levelKey: string | undefined): string | undefined {
  return levelKey && RANKS.includes(levelKey) ? `/ranks/${levelKey}.svg` : undefined
}
