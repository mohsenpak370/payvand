import { describe, expect, it } from 'vitest'
import { MARK_BACKGROUND } from './brand'
import { qrFileName, qrSheetHtml } from './qrSheet'

describe('qrFileName', () => {
  it('names the file after the code', () => {
    expect(qrFileName('Two flat whites')).toBe('two-flat-whites.svg')
    expect(qrFileName('Café  de l’Atelier')).toBe('cafe-de-l-atelier.svg')
    expect(qrFileName('  Flat white — large  ')).toBe('flat-white-large.svg')
  })

  it('falls back to a stable name when there is nothing to keep', () => {
    expect(qrFileName('')).toBe('payvand-code.svg')
    expect(qrFileName('   ')).toBe('payvand-code.svg')
    expect(qrFileName('***')).toBe('payvand-code.svg')
  })

  it('keeps a label with no latin letters instead of dropping it', () => {
    expect(qrFileName('نان و پنیر')).toBe('نان و پنیر.svg')
  })

  it('names a saved image with the extension it is saved as', () => {
    // The saved code is a PNG, so the same label has to come out as one.
    expect(qrFileName('Two flat whites', 'png')).toBe('two-flat-whites.png')
    expect(qrFileName('', 'png')).toBe('payvand-code.png')
  })

  it('turns what a filesystem refuses into separators, and caps the length', () => {
    expect(qrFileName('a/b:c*d?e"f<g>h|i')).toBe('a-b-c-d-e-f-g-h-i.svg')
    expect(qrFileName('2026/11 receipt')).toBe('2026-11-receipt.svg')
    expect(qrFileName('x'.repeat(120))).toBe(`${'x'.repeat(48)}.svg`)
  })
})

describe('qrSheetHtml', () => {
  const svg = '<svg xmlns="http://www.w3.org/2000/svg"><rect width="10" height="10"/></svg>'

  /** What the rule under the code says, which is all the plate is. */
  function plateRule(html: string): string {
    return html.match(/\.plate \{([^}]*)\}/)?.[1] ?? ''
  }

  it('is a document a print dialog can open on its own', () => {
    const html = qrSheetHtml({ svg, title: 'Flat white' })

    expect(html.startsWith('<!doctype html>')).toBe(true)
    expect(html).toContain('<title>Flat white</title>')
    expect(html).toContain(svg)
    // Paper, not a screen: the code is sized in millimetres.
    expect(html).toContain('@page')
    expect(html).toContain('78mm')
  })

  it('prints the sheet alone, with no room for the browser header and footer', () => {
    // Chrome draws the date, the URL and "1/1" inside the page margin, so a
    // zero margin is what keeps them off the paper — on either page.
    for (const theme of ['paper', 'dark'] as const) {
      const html = qrSheetHtml({ svg, title: 'Flat white', theme })

      expect(html).toMatch(/@page\s*\{\s*margin:\s*0;/)
    }
  })

  it('prints a priced counter code on a white page by default', () => {
    const html = qrSheetHtml({ svg, title: 'Flat white' })

    // A shop prints these several at a time, on the printer at the till: the
    // page is white and only the code and the shop's words carry ink.
    expect(html).toMatch(/html \{\s*background: #ffffff;/)
    // Nothing under the code and no frame around it: the white page is the
    // paper it wants, and an invisible plate would only push the code off the
    // page's centre.
    expect(plateRule(html)).not.toContain('background')
    expect(plateRule(html)).not.toContain('padding')
  })

  it('prints the shop poster in the mark navy when it is asked for', () => {
    const html = qrSheetHtml({ svg, title: 'Flat white', theme: 'dark' })

    // The page is the app's dark background, and the code sits on white so it
    // still scans there.
    expect(html).toMatch(new RegExp(`html \\{\\s*background: ${MARK_BACKGROUND};`))
    expect(plateRule(html)).toContain('background: #ffffff')
    expect(plateRule(html)).toContain('padding: 5mm')
  })

  it('carries the name, the price and the note, escaping all three', () => {
    const html = qrSheetHtml({
      svg,
      title: 'Flat white',
      name: 'Flat <white> & "co"',
      price: '3.50 USDC',
      note: 'Tap to pay'
    })

    expect(html).toContain('Flat &lt;white&gt; &amp; &quot;co&quot;')
    expect(html).toContain('<p class="price">3.50 USDC</p>')
    expect(html).toContain('<p class="note">Tap to pay</p>')
  })

  it('leaves out the lines a code has no words for', () => {
    const html = qrSheetHtml({ svg, title: 'Code' })

    expect(html).not.toContain('<h1>')
    expect(html).not.toContain('class="price"')
    expect(html).not.toContain('class="note"')
  })
})
