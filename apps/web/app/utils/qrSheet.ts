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
}

/** The printable sheet: the code, its price, and nothing of the app around it. */
export function qrSheetHtml(sheet: QrSheet): string {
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
  @page { margin: 14mm; }
  body {
    margin: 0;
    padding: 14mm;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    text-align: center;
    font-family: system-ui, -apple-system, "Segoe UI", sans-serif;
    color: #111;
  }
  svg { width: 78mm; height: auto; }
  h1 { margin: 0; font-size: 18px; }
  .description { margin: 0; max-width: 110mm; font-size: 13px; line-height: 1.4; color: #333; }
  .price { margin: 0; font-size: 16px; font-weight: 600; font-variant-numeric: tabular-nums; }
  .note { margin: 0; font-size: 12px; color: #555; }
</style>
</head>
<body>
${sheet.svg}
${lines}
</body>
</html>
`
}

/**
 * How long a download's blob URL stays alive after the click.
 *
 * Safari reads the blob while the click is still unwinding: a URL revoked in
 * the same tick is already gone by the time it asks for the bytes, so it
 * cancels the download instead of saving it. Waiting is the whole fix, and a
 * minute costs one small object.
 */
const DOWNLOAD_URL_LIFETIME_MS = 60_000

/** The side of the square PNG, in pixels — a code at a print shop's resolution. */
const PNG_SIDE = 1024

/** Hands a blob to the browser as a file of the given name. */
function download(blob: Blob, fileName: string): void {
  const url = URL.createObjectURL(blob)
  const link = document.createElement('a')
  link.href = url
  link.download = fileName
  document.body.append(link)
  link.click()
  link.remove()
  setTimeout(() => URL.revokeObjectURL(url), DOWNLOAD_URL_LIFETIME_MS)
}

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
    download(await pngBlob(svg), fileName)
  } catch {
    download(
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
