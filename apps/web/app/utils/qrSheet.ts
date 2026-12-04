/**
 * The paper and file versions of a permanent code.
 *
 * A one-time invoice is stale as soon as it settles, so nothing offers to keep
 * one. A shop's permanent code is the opposite — it is made to be printed, stuck
 * on a counter, or sent to a printer — so it gets both: the code saved as a PNG,
 * and a sheet of its own for the print dialog.
 *
 * The sheet is built here rather than printing the seller's page: the app's
 * header, tabs and buttons would all land on the paper and the code would be
 * sized by whatever the window happened to be. The SVG carries its own mark as
 * a data URI, so the document is self-contained and prints as vectors.
 */

import { MARK_BACKGROUND } from './brand'
import { downloadBlob } from './download'

const FALLBACK_NAME = 'payvand-code'

/**
 * The name the saved file lands under: the code's own label, made safe for a
 * filesystem. A label with no latin letters (a Persian shop name, say) keeps its
 * own characters rather than becoming the generic fallback.
 */
export function qrFileName(label: string, extension = 'svg'): string {
  const slug = label
    .normalize('NFKD')
    .replace(/[\u0300-\u036F]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 48)
  if (slug) return `${slug}.${extension}`

  // Control characters and the separators every filesystem refuses; filtered
  // one character at a time so no regex has to name them.
  const refused = '\\/:*?"<>|'
  const kept = [...label]
    .filter(char => char.charCodeAt(0) > 31 && !refused.includes(char))
    .join('')
    .trim()
    .slice(0, 48)
  return `${kept || FALLBACK_NAME}.${extension}`
}

function escapeHtml(value: string): string {
  return value
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;')
}

export interface QrSheet {
  /** The self-contained SVG the app already drew, mark included. */
  svg: string
  /** The document's title, which is also the name the PDF is offered under. */
  title: string
  /** What the code is for, when the seller named it. */
  name?: string
  /** A shop's own words under its name — what it sells, where it is. */
  description?: string
  /** What one payment costs, already formatted with its unit. */
  price?: string
  /** One line of guidance under the price. */
  note?: string
  /**
   * The paper it is printed on. A priced counter code prints on white by
   * default; the one poster a shop puts in its window asks for `dark`.
   */
  theme?: 'paper' | 'dark'
}

interface SheetInk {
  /** The page, edge to edge. */
  page: string
  /** The shop's name, and the price under it. */
  name: string
  /** The shop's own words about itself. */
  detail: string
  /** The one line of guidance at the foot. */
  note: string
}

/**
 * The two inks the sheet is printed in.
 *
 * A dark sheet covers every millimetre of an A4 in the mark's navy: the look the
 * app has, and the right one for the single poster a shop puts in its window.
 * It is also a page of solid ink, so it is the sheet a caller asks for rather
 * than the one it gets. A shop printing the priced codes for its counter prints
 * several at a time, on whatever printer is at the till, so those come out as a
 * white page carrying only the code and the shop's own words.
 */
const INKS: Record<'paper' | 'dark', SheetInk> = {
  paper: { page: '#ffffff', name: MARK_BACKGROUND, detail: '#334155', note: '#64748b' },
  dark: { page: MARK_BACKGROUND, name: '#f8fafc', detail: '#cbd5e1', note: '#94a3b8' }
}

/**
 * The printable sheet: the code, its price, and nothing of the app around it.
 *
 * The page margin is zero on purpose. A browser draws its own header and footer
 * — the date, the page's URL, "1/1" — inside the page margin, so a margin of
 * any width brings them back; at zero there is no room for them and the sheet is
 * what gets printed. The zero margin is also what lets the background reach the
 * paper edge, which is why the centring happens inside the body's own padding.
 *
 * The sheet prints in one of two inks (`QrSheet.theme`): a white page by
 * default, and the mark's navy across the whole page for the one poster a shop
 * puts in its window.
 */
export function qrSheetHtml(sheet: QrSheet): string {
  const ink = INKS[sheet.theme ?? 'paper']
  // Paper under the code, which only the dark sheet needs: its modules are dark
  // dots on nothing at all, so without it they would be a code on a dark page,
  // which no camera reads. A white page is already the paper the code wants.
  const plate = sheet.theme === 'dark'
    ? 'background: #ffffff; padding: 5mm; border-radius: 5mm;'
    : ''
  const lines = [
    sheet.name ? `<h1>${escapeHtml(sheet.name)}</h1>` : '',
    sheet.description ? `<p class="description">${escapeHtml(sheet.description)}</p>` : '',
    sheet.price ? `<p class="price">${escapeHtml(sheet.price)}</p>` : '',
    sheet.note ? `<p class="note">${escapeHtml(sheet.note)}</p>` : ''
  ].filter(Boolean).join('')

  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>${escapeHtml(sheet.title)}</title>
<style>
  /* Zero margin: the browser's date, URL and page number are drawn in the page
     margin, so there is none to draw them in. */
  @page { margin: 0; }
  html, body { height: 100%; margin: 0; }
  html {
    background: ${ink.page};
    -webkit-print-color-adjust: exact;
    print-color-adjust: exact;
  }
  body {
    box-sizing: border-box;
    min-height: 100vh;
    padding: 18mm 14mm;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6mm;
    text-align: center;
    font-family: system-ui, -apple-system, "Segoe UI", sans-serif;
    background: ${ink.page};
    color: ${ink.name};
    -webkit-print-color-adjust: exact;
    print-color-adjust: exact;
  }
  .plate { line-height: 0; ${plate} }
  svg { width: 78mm; height: auto; }
  h1 { margin: 0; font-size: 18px; }
  .description { margin: 0; max-width: 110mm; font-size: 13px; line-height: 1.4; color: ${ink.detail}; }
  .price { margin: 0; font-size: 16px; font-weight: 600; font-variant-numeric: tabular-nums; }
  .note { margin: 0; font-size: 12px; color: ${ink.note}; }
</style>
</head>
<body>
<div class="plate">${sheet.svg}</div>
${lines}
</body>
</html>
`
}

/** The side of the square PNG, in pixels — a code at a print shop's resolution. */
const PNG_SIDE = 1024

/**
 * The code as a PNG, which is the one image format every phone gallery, chat
 * app and print shop takes without asking what an SVG is. The SVG is drawn into
 * a canvas at a fixed size and the canvas is saved: the code scales as vectors
 * into that size, so the file stays sharp.
 *
 * If the canvas is unavailable (an old browser, a locked-down webview), the SVG
 * is saved under the same name instead: a slightly awkward file beats no file.
 */
export async function savePng(svg: string, fileName: string): Promise<void> {
  try {
    downloadBlob(await pngBlob(svg), fileName)
  } catch {
    downloadBlob(
      new Blob([svg], { type: 'image/svg+xml;charset=utf-8' }),
      fileName.replace(/\.png$/i, '.svg')
    )
  }
}

async function pngBlob(svg: string): Promise<Blob> {
  const image = await loadImage(
    `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`
  )
  const canvas = document.createElement('canvas')
  canvas.width = PNG_SIDE
  canvas.height = PNG_SIDE
  const context = canvas.getContext('2d')
  if (!context) throw new Error('no 2d context')
  // A code on a transparent background reads as black on black in some
  // viewers, so the paper it will be printed on is part of the picture.
  context.fillStyle = '#ffffff'
  context.fillRect(0, 0, PNG_SIDE, PNG_SIDE)
  context.drawImage(image, 0, 0, PNG_SIDE, PNG_SIDE)
  return await new Promise<Blob>((resolve, reject) => {
    canvas.toBlob(
      blob => (blob ? resolve(blob) : reject(new Error('no png'))),
      'image/png'
    )
  })
}

function loadImage(src: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const image = new Image()
    image.onload = () => resolve(image)
    image.onerror = () => reject(new Error('the code could not be drawn'))
    image.src = src
  })
}

/**
 * The sheet in a window of its own, which is the only way the print dialog shows
 * the code alone. A blocked popup falls back to printing the page: not as clean,
 * but the code still reaches paper.
 */
export function printQrSheet(html: string, title: string): void {
  const url = URL.createObjectURL(new Blob([html], { type: 'text/html;charset=utf-8' }))
  const win = window.open(url, '_blank')
  if (!win) {
    URL.revokeObjectURL(url)
    window.print()
    return
  }
  win.document.title = title
  // Nothing in the sheet loads from elsewhere, so `load` means the SVG is laid
  // out; printing before it is what produces a blank first page.
  win.addEventListener('load', () => {
    win.focus()
    win.print()
    URL.revokeObjectURL(url)
  }, { once: true })
}
