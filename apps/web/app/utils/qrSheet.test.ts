import { describe, expect, it } from 'vitest'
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

  it('is a document a print dialog can open on its own', () => {
    const html = qrSheetHtml({ svg, title: 'Flat white' })

    expect(html.startsWith('<!doctype html>')).toBe(true)
    expect(html).toContain('<title>Flat white</title>')
    expect(html).toContain(svg)
    // Paper, not a screen: the code is sized in millimetres.
    expect(html).toContain('@page')
    expect(html).toContain('78mm')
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
