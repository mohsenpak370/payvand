/**
 * A shop's customer-page look: ready-made templates and the accent, font and
 * layout a seller can tune. Everything here is pure so it can be tested
 * without mounting the shop page or its editor.
 *
 * The accent is always a six-digit hex colour (the API refuses anything else),
 * so placing it in a style variable is safe. The page root sets Nuxt UI's
 * primary variables from it, and every primary button inside the shop follows
 * the seller's colour.
 */
import type { ShopAppearance, ShopColorMode, ShopFont, ShopLayout, ShopPattern, ShopTheme } from '#shared/shop'

export const SHOP_THEMES: readonly ShopTheme[] = ['classic', 'soft', 'bold']
export const SHOP_FONTS: readonly ShopFont[] = [
  'sans',
  'serif',
  'mono',
  'poppins',
  'quicksand',
  'playfair',
  'lora',
  'oswald'
]
export const SHOP_LAYOUTS: readonly ShopLayout[] = ['list', 'grid']
export const SHOP_PATTERNS: readonly ShopPattern[] = [
  'none',
  'fashion',
  'food',
  'fastfood',
  'beauty',
  'grocery',
  'icecream',
  'coffee',
  'pinstripe',
  'dots',
  'checker',
  'rings',
  'awning'
]
export const SHOP_COLOR_MODES: readonly ShopColorMode[] = ['auto', 'light', 'dark']

export const DEFAULT_SHOP_APPEARANCE: ShopAppearance = {
  theme: 'classic',
  accent: '#3f65e8',
  font: 'sans',
  layout: 'list',
  pattern: 'none',
  color_mode: 'auto'
}

export interface ShopTemplate extends Omit<ShopAppearance, 'pattern' | 'color_mode'> {
  id: string
  /** Locale key of the template's name, read as `$t(nameKey)`. */
  nameKey: string
  /** Locale key of the one-line description under its name. */
  hintKey: string
}

/**
 * Ready-made looks a seller can pick in one tap. Each bundles a surface style,
 * accent colour, typeface and layout; after picking one the seller can still
 * change any part on its own.
 */
export const SHOP_TEMPLATES: readonly ShopTemplate[] = [
  {
    id: 'classic',
    theme: 'classic',
    accent: '#3f65e8',
    font: 'sans',
    layout: 'list',
    nameKey: 'shopEditor.templateClassic',
    hintKey: 'shopEditor.templateClassicHint'
  },
  {
    id: 'warm',
    theme: 'soft',
    accent: '#b45309',
    font: 'serif',
    layout: 'list',
    nameKey: 'shopEditor.templateWarm',
    hintKey: 'shopEditor.templateWarmHint'
  },
  {
    id: 'boutique',
    theme: 'soft',
    accent: '#be185d',
    font: 'serif',
    layout: 'grid',
    nameKey: 'shopEditor.templateBoutique',
    hintKey: 'shopEditor.templateBoutiqueHint'
  },
  {
    id: 'market',
    theme: 'soft',
    accent: '#047857',
    font: 'sans',
    layout: 'grid',
    nameKey: 'shopEditor.templateMarket',
    hintKey: 'shopEditor.templateMarketHint'
  },
  {
    id: 'bold',
    theme: 'bold',
    accent: '#1d4ed8',
    font: 'sans',
    layout: 'list',
    nameKey: 'shopEditor.templateBold',
    hintKey: 'shopEditor.templateBoldHint'
  }
]

const HEX_COLOR = /^#[0-9a-f]{6}$/i

/** Whether a value is a six-digit hex colour the page may style with. */
export function isHexColor(value: string): boolean {
  return HEX_COLOR.test(value.trim())
}

/** A valid accent in lowercase, or `null` when the value is not a colour. */
export function normalizeAccent(value: string | null | undefined): string | null {
  if (!value) return null
  const trimmed = value.trim().toLowerCase()
  return HEX_COLOR.test(trimmed) ? trimmed : null
}

const LIGHT_ACCENT_INK = '#ffffff'
const DARK_ACCENT_INK = '#111827'

function hexLuminance(hex: string): number {
  const channel = (offset: number) => {
    const srgb = parseInt(hex.slice(offset, offset + 2), 16) / 255
    return srgb <= 0.04045 ? srgb / 12.92 : ((srgb + 0.055) / 1.055) ** 2.4
  }
  return 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
}

/**
 * Text that stays readable on an accent fill: white on dark accents and dark
 * ink on pale ones, whichever has the higher contrast ratio.
 */
export function shopAccentInk(accentInput?: string | null): string {
  const accent = normalizeAccent(accentInput) ?? DEFAULT_SHOP_APPEARANCE.accent
  const luminance = hexLuminance(accent)
  const darkLuminance = hexLuminance(DARK_ACCENT_INK)
  const whiteContrast = 1.05 / (luminance + 0.05)
  const darkContrast = (luminance + 0.05) / (darkLuminance + 0.05)
  return darkContrast > whiteContrast ? DARK_ACCENT_INK : LIGHT_ACCENT_INK
}

function allowed<T extends string>(value: unknown, list: readonly T[]): value is T {
  return typeof value === 'string' && (list as readonly string[]).includes(value)
}

/**
 * The look a shop actually renders with: every field checked against its closed
 * set, with the classic defaults filling anything missing or invalid. An older
 * shop response without the fields therefore reads as the classic page it had.
 */
export function resolveShopAppearance(input?: Partial<ShopAppearance> | null): ShopAppearance {
  const theme = input?.theme
  const font = input?.font
  const layout = input?.layout
  const pattern = input?.pattern
  const colorMode = input?.color_mode
  return {
    theme: allowed(theme, SHOP_THEMES) ? theme : DEFAULT_SHOP_APPEARANCE.theme,
    accent: normalizeAccent(input?.accent) ?? DEFAULT_SHOP_APPEARANCE.accent,
    font: allowed(font, SHOP_FONTS) ? font : DEFAULT_SHOP_APPEARANCE.font,
    layout: allowed(layout, SHOP_LAYOUTS) ? layout : DEFAULT_SHOP_APPEARANCE.layout,
    pattern: allowed(pattern, SHOP_PATTERNS) ? pattern : DEFAULT_SHOP_APPEARANCE.pattern,
    color_mode: allowed(colorMode, SHOP_COLOR_MODES) ? colorMode : DEFAULT_SHOP_APPEARANCE.color_mode
  }
}

/** The template this look matches exactly, or `null` when it was customised. */
export function activeTemplateId(appearance: Partial<ShopAppearance>): string | null {
  const resolved = resolveShopAppearance(appearance)
  const match = SHOP_TEMPLATES.find(template =>
    template.theme === resolved.theme
    && template.accent === resolved.accent
    && template.font === resolved.font
    && template.layout === resolved.layout
  )
  return match?.id ?? null
}

/**
 * The classes that draw a header-card pattern, or an empty string for plain.
 * The bold theme adds a light-ink modifier so the pattern stays visible on the
 * filled accent header.
 */
export function shopPatternClass(patternInput?: string | null, theme?: ShopTheme): string {
  const pattern = allowed(patternInput, SHOP_PATTERNS) ? patternInput : 'none'
  if (pattern === 'none') return ''
  const bold = theme === 'bold' ? ' shop-pattern-bold' : ''
  return `shop-pattern shop-pattern-${pattern}${bold}`
}

/** The Tailwind family class for a chosen typeface. */
export function shopFontClass(font: ShopFont): string {
  if (font === 'sans' || font === 'serif' || font === 'mono') return `font-${font}`
  return `font-shop-${font}`
}

/** The surface style a theme paints the page background with. */
export function shopSurfaceStyle(theme: ShopTheme): Record<string, string> {
  if (theme === 'classic') return {}
  const strength = theme === 'bold' ? 10 : 12
  return {
    backgroundImage: `radial-gradient(60% 38% at 50% 0%, color-mix(in oklab, var(--shop-accent) ${strength}%, transparent), transparent 72%)`,
    backgroundRepeat: 'no-repeat'
  }
}

/**
 * Inline style variables that make Nuxt UI's primary colour follow the shop's
 * accent inside the page. The full scale is mixed from the one colour so dark
 * mode and hover states stay in the same hue.
 */
export function shopAccentStyle(accentInput?: string | null): Record<string, string> {
  const accent = normalizeAccent(accentInput) ?? DEFAULT_SHOP_APPEARANCE.accent
  const mix = (percent: number, other: string) =>
    `color-mix(in oklab, ${accent} ${percent}%, ${other})`
  return {
    '--shop-accent': accent,
    '--shop-accent-ink': shopAccentInk(accent),
    '--ui-primary': accent,
    '--ui-color-primary-50': mix(8, 'white'),
    '--ui-color-primary-100': mix(16, 'white'),
    '--ui-color-primary-200': mix(30, 'white'),
    '--ui-color-primary-300': mix(45, 'white'),
    '--ui-color-primary-400': mix(78, 'white'),
    '--ui-color-primary-500': accent,
    '--ui-color-primary-600': mix(88, 'black'),
    '--ui-color-primary-700': mix(75, 'black'),
    '--ui-color-primary-800': mix(62, 'black'),
    '--ui-color-primary-900': mix(50, 'black'),
    '--ui-color-primary-950': mix(35, 'black')
  }
}
