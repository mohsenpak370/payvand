import { readdirSync, readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { isKidsPath } from '#shared/kids'
import { kidsModeOn } from './kidsMode'
import { pickKidsValidators } from './kidsValidators'

const app = fileURLToPath(new URL('../', import.meta.url))
const read = (path: string) => readFileSync(`${app}${path}`, 'utf8')

/** Every file that draws a kids screen. */
const screens = [
  'layouts/kids.vue',
  'pages/kids.vue',
  ...readdirSync(`${app}pages/kids`, { recursive: true, encoding: 'utf8' })
    .filter(file => file.endsWith('.vue')).map(file => `pages/kids/${file}`),
  ...readdirSync(`${app}components`)
    .filter(file => /^Kids.*\.vue$/.test(file)).map(file => `components/${file}`)
]

afterEach(() => vi.unstubAllGlobals())

describe('the kids link lock', () => {
  it('leaves /kids only through the exit, and the app only for Circle\'s faucet', () => {
    expect(screens.length).toBeGreaterThan(14)
    const outside = screens.flatMap(file =>
      [...read(file).matchAll(/["'`]((?:https?:\/)?\/[a-z[$]?[^"'`\s]*)["'`]/g)]
        .map(match => match[1]!)
        .filter(target => target !== '/logo.png' && !isKidsPath(target))
        .map(target => `${file} ${target}`)
    )
    expect(outside.sort()).toEqual([
      'components/KidsMoneyCard.vue https://faucet.circle.com/',
      // `askExit` with nothing saved yet, and `confirmExit` after the confirm.
      'layouts/kids.vue /',
      'layouts/kids.vue /'
    ])
  })

  it('sends every other way out to the exit confirm', () => {
    expect(read('pages/kids.vue')).toMatch(/onBeforeRouteLeave\(\(\) => \{[^}]*exitAsked\.value = true\s+return false/)
    expect(read('pages/kids/[...slug].vue')).toContain('navigateTo(kidsHomePath()')
  })

  it('shows the test-money note on the layout every kids page uses', () => {
    expect(read('pages/kids.vue')).toContain('layout: \'kids\', middleware: \'kids\'')
    expect(read('layouts/kids.vue')).toContain('$t(\'kids.testMoney\')')
    for (const file of screens.filter(file => file.startsWith('pages/kids/'))) {
      expect(read(file), file).not.toContain('layout:')
    }
  })

  it('never offers an NFT, a real wallet or a session', () => {
    for (const file of screens) {
      expect(read(file), file).not.toMatch(/BadgeNftClaim|WalletConnect|useSolanaWallet|authHeaders|useAuth\b/)
    }
  })
})

describe('the ways into kids mode', () => {
  it('needs the flag and devnet together', () => {
    const on = (kidsMode: string, cluster: string) => {
      vi.stubGlobal('useRuntimeConfig', () => ({ public: { kidsMode, cluster } }))
      return kidsModeOn()
    }
    expect(on('on', 'devnet')).toBe(true)
    expect(on('off', 'devnet')).toBe(false)
    expect(on('on', 'mainnet')).toBe(false)
    expect(on('on', 'testnet')).toBe(false)
  })

  it('shows the landing and signup links only then', () => {
    for (const file of ['pages/index.vue', 'pages/(auth)/signup.vue']) {
      const source = read(file)
      expect(source, file).toContain('const kidsOn = kidsModeOn()')
      expect(source, file).toMatch(/v-if="kidsOn"[\s\S]{0,400}kidsHomePath\(\)/)
      expect(source.match(/kidsHomePath\(\)/g), file).toHaveLength(1)
    }
  })
})

describe('the validators to compare', () => {
  it('mixes the biggest with the ones that keep the least', () => {
    const one = (name: string, sol: number, commission: number) =>
      ({ votePubkey: name, activatedStake: BigInt(sol) * 1_000_000_000n, commission })
    const picked = pickKidsValidators([
      one('small', 1, 100), one('cheap', 5, 0), one('big', 100, 95), one('huge', 200, 95), one('fair', 9, 5)
    ], 2)
    expect(picked.map(entry => entry.address)).toEqual(['huge', 'big', 'fair', 'cheap'])
    expect(picked[0]).toEqual({ address: 'huge', stake: 200, commission: 95 })
    expect(pickKidsValidators([])).toEqual([])
  })
})
