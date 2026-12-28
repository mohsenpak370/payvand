import { existsSync, readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import { BADGE_ART, badgeActions } from './badges'

const url = (path: string) => fileURLToPath(new URL(path, import.meta.url))

/** The keys the API sends, read from its rules so a new badge cannot be missed. */
const KEYS = [...readFileSync(url('../../../api/src/progress/rules.rs'), 'utf8')
  .split('pub const BADGES')[1]!
  .matchAll(/key: "([a-z_]+)"/g)].map(match => match[1]!)

describe('badges', () => {
  it.each(KEYS)('%s has art and a name and rule', (key) => {
    expect(existsSync(url(`../../public${BADGE_ART[key]}`))).toBe(true)
    const en = JSON.parse(readFileSync(url('../../i18n/locales/en.json'), 'utf8'))
    expect(en.profile.progress.badges[key]).toEqual({
      name: expect.any(String),
      rule: expect.any(String)
    })
  })

  it('links every badge that can still be worked toward to a page that exists', () => {
    expect(KEYS.filter(key => badgeActions(key).length === 0)).toEqual(['early_adopter'])
    for (const action of KEYS.flatMap(badgeActions)) {
      const page = `../pages${action.to}`
      expect(existsSync(url(`${page}.vue`)) || existsSync(url(`${page}/index.vue`)), action.to).toBe(true)
    }
  })
})
