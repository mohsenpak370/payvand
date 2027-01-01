import { KIDS_CURRENCIES, type KidsCurrency } from '#shared/kids'
import { readStoredObject, writeStoredObject } from './persistedJson'

const PROFILE_KEY = 'payvand:kids-profile'
const AIRDROP_KEY = 'payvand:kids-airdrop'
const CIRCLE_KEY = 'payvand:kids-circle-faucet'

export const KIDS_NICKNAME_MAX = 20

/** What the child fills in on the first screen. It never leaves the device. */
export interface KidsProfile {
  nickname: string
  currency: KidsCurrency
}

export function isKidsCurrency(value: unknown): value is KidsCurrency {
  return KIDS_CURRENCIES.includes(value as KidsCurrency)
}

/** Null until a nickname and a coin are both picked. */
export function readKidsProfile(): KidsProfile | null {
  const stored = readStoredObject(PROFILE_KEY)
  const nickname = typeof stored?.nickname === 'string'
    ? stored.nickname.trim().slice(0, KIDS_NICKNAME_MAX)
    : ''
  return nickname && isKidsCurrency(stored?.currency) ? { nickname, currency: stored.currency } : null
}

export function saveKidsProfile(profile: KidsProfile): void {
  writeStoredObject(PROFILE_KEY, { ...profile })
}

/**
 * Part of "Exit kids mode". It leaves the airdrop mark: each device gets test
 * money once, and leaving and coming back must not start that over. A pending
 * Circle faucet trip is cleared, because the next wallet starts fresh.
 */
export function clearKidsProfile(): void {
  writeStoredObject(PROFILE_KEY, null)
  writeStoredObject(CIRCLE_KEY, null)
}

export function kidsAirdropReceived(): boolean {
  return readStoredObject(AIRDROP_KEY) !== null
}

export function markKidsAirdropReceived(): void {
  writeStoredObject(AIRDROP_KEY, { received: true })
}

/** The balance when the child left for Circle's faucet, or null when they did not. */
export function kidsCircleFaucetOpened(): number | null {
  const stored = readStoredObject(CIRCLE_KEY)
  return typeof stored?.balance === 'number' ? stored.balance : null
}

export function markKidsCircleFaucetOpened(balance: number): void {
  writeStoredObject(CIRCLE_KEY, { balance })
}

export function clearKidsCircleFaucetOpened(): void {
  writeStoredObject(CIRCLE_KEY, null)
}
