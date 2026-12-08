/**
 * The hero's code carries the Payvand mark in its middle.
 *
 * The code is drawn as one rounded dot per module, and a mark simply laid on top
 * leaves the dots at its edge half covered — a shape a camera reads as neither a
 * module nor a gap. So the plate the mark sits on is cut on the code's own module
 * grid: it starts and ends between modules, which makes every dot either wholly
 * inside it (hidden) or wholly outside it (visible).
 *
 * `useSolanaQrCode().generate()` accepts a typed `logo` (with
 * `logoBackgroundColor` and `logoMargin`) since @vue-solana/nuxt 4.12, and this
 * module stays as well: the generator draws that logo at an arbitrary pixel
 * offset without clearing the modules it covers, which is the half-covered dot
 * this file exists to avoid. Only the clearing and the reveal tiles live here;
 * the code's styling is the typed options the components pass to `generate`.
 */
import { MARK_BACKGROUND } from './brand'

/** The quiet zone the generator draws, in the SVG's own units. */
export const QR_MARGIN = 2

/** `dotSize = cellSize * 0.8` in the generator (`@vue-solana/core`). */
const DOT_SHARE = 0.8

export interface QrGrid {
  /** One module's width, in the SVG's own units. */
  cell: number
  /** Modules per side. */
  count: number
  /** The quiet zone, in the same units. */
  margin: number
}

/**
 * The grid behind the markup `useSolanaQrCode().generate` returned.
 *
 * The module dots are the only rects that repeat: the three finder patterns
 * contribute six rects in all, so the commonest width is the dot, and the cell
 * it sits in is that divided by the generator's 80% share.
 */
export function readGrid(svg: string, size: number): QrGrid | null {
  const widths = [
    ...svg.matchAll(/<rect [^>]*width="([\d.]+)"[^>]*rx="[\d.]+" ry="[\d.]+"/g)
  ].map(match => Number(match[1]))
  if (!widths.length) return null

  const seen = new Map<number, number>()
  for (const width of widths) seen.set(width, (seen.get(width) ?? 0) + 1)
  const commonest = [...seen.entries()].sort((a, b) => b[1] - a[1])[0]
  if (!commonest) return null

  const cell = commonest[0] / DOT_SHARE
  const count = Math.round((size - QR_MARGIN * 2) / cell)
  if (!Number.isFinite(cell) || count < 21) return null
  return { cell, count, margin: QR_MARGIN }
}

export interface QrPlate {
  /** Left and top edge, in the SVG's own units. */
  x: number
  y: number
  /** Width and height of the plate, a whole number of modules. */
  side: number
  /** The plate's width against the code, for sizing the mark over it. */
  share: number
}

/**
 * The mark's plate: `cells` modules across, centred.
 *
 * Both the code's side count and the plate's are odd, so the square is centred
 * on a module rather than on a seam and its edges land exactly between modules.
 * Nothing here can move it off the grid, which is the property the dots need.
 */
export function coverBox(grid: QrGrid, size: number, cells = 11): QrPlate | null {
  // Eight modules at least are left around it, so the finder patterns stay whole.
  let across = Math.min(cells, grid.count - 8)
  if (across % 2 === 0) across -= 1
  if (across < 3) return null
  if ((grid.count - across) % 2 !== 0) return null

  const side = across * grid.cell
  const x = (size - side) / 2
  return { x, y: x, side, share: side / size }
}

/**
 * The code with its middle cleared: a plate in the mark's own background
 * (`MARK_BACKGROUND`, the tile `PayvandLogoDraw.vue` draws), over the dots inside
 * it and touching nothing outside it.
 */
export function clearMiddle(svg: string, plate: QrPlate): string {
  const radius = plate.side * 0.05
  const rect = `<rect x="${plate.x}" y="${plate.y}" width="${plate.side}" height="${plate.side}" rx="${radius}" ry="${radius}" fill="${MARK_BACKGROUND}"/>`
  return svg.replace('</svg>', `${rect}</svg>`)
}

/**
 * The squares the hero's code is revealed through, cut on its module grid.
 *
 * A reveal square whose edge crossed a dot would show half of it for a moment,
 * so every square is a block of whole modules: its edges fall in the gaps
 * between dots, which are paper either side. The whole code is cut the same
 * way — the finder patterns and the mark's plate too, so they resolve pixel by
 * pixel with everything else — into `modules`-wide tiles, the last row and
 * column narrower when the module count does not divide evenly.
 *
 * Each square comes back as an SVG path in the code's own units, so it lays
 * over the markup exactly.
 */
export function revealSquares(grid: QrGrid, modules = 2): string[] {
  const { cell, count, margin } = grid
  const squares: string[] = []
  for (let row = 0; row < count; row += modules) {
    for (let col = 0; col < count; col += modules) {
      const width = Math.min(modules, count - col) * cell
      const height = Math.min(modules, count - row) * cell
      const x = margin + col * cell
      const y = margin + row * cell
      squares.push(`M${x} ${y}h${width}v${height}h${-width}Z`)
    }
  }
  return squares
}
