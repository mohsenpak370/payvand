import { existsSync, readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import { rankArt } from './ranks'

const url = (path: string) => fileURLToPath(new URL(path, import.meta.url))

/** The level keys the API sends, read from its rules. */
const KEYS = [...readFileSync(url('../../../api/src/progress/rules.rs'), 'utf8')
  .split('pub const LEVELS')[1]!
  .split('];')[0]!
  .matchAll(/key: "([a-z_]+)"/g)].map(match => match[1]!)

describe('rankArt', () => {
  it('has an insignia for every level', () => {
    expect(KEYS).toHaveLength(7)
    for (const key of KEYS) expect(existsSync(url(`../../public${rankArt(key)}`)), key).toBe(true)
  })

  it('answers nothing before the level is known', () => {
    expect(rankArt(undefined)).toBeUndefined()
    expect(rankArt('admiral')).toBeUndefined()
  })
})
