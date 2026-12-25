import { existsSync, readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

/**
 * Persian text in the serif and mono stacks has to reach a self-hosted face
 * before the browser picks a system font.
 */

const CSS = readFileSync(
  fileURLToPath(new URL('../assets/css/main.css', import.meta.url)),
  'utf8'
)

const PERSIAN_FACES = [
  { family: 'Baloo Bhaijaan 2', file: 'baloo-bhaijaan-2-arabic-var.woff2' },
  { family: 'Playpen Sans Arabic', file: 'playpen-sans-arabic-var.woff2' },
  { family: 'El Messiri', file: 'el-messiri-arabic-var.woff2' },
  { family: 'Noto Sans Arabic', file: 'noto-sans-arabic-var.woff2' }
] as const

function fontStack(name: 'serif' | 'mono'): string {
  const match = CSS.match(new RegExp(`--font-${name}:\\s*([^;]+);`))
  if (!match) throw new Error(`missing --font-${name}`)
  return match[1]!
}

describe('Persian faces in the serif and mono stacks', () => {
  it('lists every Persian face in both stacks before the system fallbacks', () => {
    for (const [name, system] of [['serif', 'ui-serif'], ['mono', 'ui-monospace']] as const) {
      const stack = fontStack(name)
      const systemAt = stack.indexOf(system)
      for (const { family } of PERSIAN_FACES) {
        const familyAt = stack.indexOf(`'${family}'`)
        expect(familyAt, `${family} in --font-${name}`).toBeGreaterThanOrEqual(0)
        expect(familyAt, `${family} must come before ${system}`).toBeLessThan(systemAt)
      }
    }
  })

  it('self-hosts each face as an Arabic subset that exists on disk', () => {
    for (const { family, file } of PERSIAN_FACES) {
      expect(CSS, `${family} has no @font-face`).toContain(`font-family: '${family}';`)
      expect(CSS, `${family} is not an Arabic subset`).toContain(`/fonts/${file}`)
      expect(
        existsSync(fileURLToPath(new URL(`../../public/fonts/${file}`, import.meta.url))),
        `${file} is missing`
      ).toBe(true)
    }
    expect(CSS).toMatch(/unicode-range:\s*U\+0600-06FF/)
  })
})
