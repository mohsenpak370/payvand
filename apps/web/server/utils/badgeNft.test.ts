import { existsSync, readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import { BADGE_ART } from '../../app/utils/badges'
import { BADGE_NFT_NAMES, badgeNftMetadata } from './badgeNft'

const url = (path: string) => fileURLToPath(new URL(path, import.meta.url))

describe('badge NFT metadata', () => {
  it('knows every badge by the name the app shows', () => {
    const { badges } = JSON.parse(readFileSync(url('../../i18n/locales/en.json'), 'utf8')).profile.progress
    expect(Object.keys(BADGE_NFT_NAMES).sort()).toEqual(Object.keys(BADGE_ART).sort())
    for (const [key, name] of Object.entries(BADGE_NFT_NAMES)) expect(name).toBe(badges[key].name)
  })

  it.each(Object.keys(BADGE_NFT_NAMES))('%s points at a picture that exists and says it cannot be sold', (key) => {
    const metadata = badgeNftMetadata(key, 'https://example.com/')!
    expect(metadata.image).toMatch(/^https:\/\/example\.com\/badges\/nft\//)
    expect(existsSync(url(`../../public${new URL(metadata.image).pathname}`))).toBe(true)
    expect(metadata.description).toContain('cannot be sold')
  })

  it('answers nothing for a key that is not a badge', () => {
    expect(badgeNftMetadata('nope', 'https://example.com')).toBeNull()
    expect(badgeNftMetadata('constructor', 'https://example.com')).toBeNull()
  })
})
