<script setup lang="ts">
// A soft, aurora-like glow that rides the border of whatever it wraps, after
// `border-beam` (MIT, Jakub Antalik, libraries.dev/beam), which is React only.
//
// A short comet of blurred colour blobs travels along the border at the same
// speed in pixels whatever the card's size, so a wide card is neither swept in
// a blink nor its blobs strung far apart. It is not a rigid shape: every blob
// keeps its own rhythm, reaching further into the card and pulling back,
// brightening and dimming, so the comet flickers like a live aurora curtain.
// The colours are the logo's: indigo to blue to cyan, with a violet and a mint
// shimmer at the edges and a hue that drifts only a little either way.
//
// The comet is drawn twice: blurred and faint, bleeding into the card as an
// inner glow, and cut to the 1px border as the bright stroke.
//
// The blobs are placed from a rAF loop rather than CSS `offset-path`, which
// Chromium misplaces once the element is rotated to face along the path. The
// loop only runs while the card is active and on screen, and not at all for
// reduced-motion users, who get a still comet.
//
// The wrapper clips, so the child must not spill outside its box. Give the
// wrapper the child's corner radius as a class (e.g. `rounded-lg`); the path
// reads it back from the computed style.
const props = withDefaults(defineProps<{
  active?: boolean
}>(), {
  active: true
})

const layers = ['glow', 'stroke'] as const

// Head first. `ahead` is how far along the border each blob leads the tail,
// in px; they overlap into one comet. `rhythm` is two frequencies (Hz) and a
// phase, distinct per blob so no two rise and fall together. Sizes and
// colours are in the CSS, in the same order.
const BLOBS = [
  { ahead: 330, rhythm: [0.9, 0.37, 0.0] },
  { ahead: 275, rhythm: [0.61, 1.13, 1.7] },
  { ahead: 220, rhythm: [0.83, 0.29, 3.1] },
  { ahead: 165, rhythm: [0.47, 0.97, 4.6] },
  { ahead: 110, rhythm: [0.71, 0.41, 2.3] },
  { ahead: 55, rhythm: [0.53, 1.07, 5.4] },
  { ahead: 0, rhythm: [0.39, 0.67, 0.9] }
] as const

// The comet's speed along the border, in px/s, and where a still comet sits
// (as a fraction of the way round).
const SPEED = 160
const STILL_AT = 0.2

const root = ref<HTMLElement>()
const blobEls = ref<HTMLElement[]>([])

let width = 0
let height = 0
let radius = 0
let travelled = 0
let clock = 0
let last = 0
let frame = 0
let onScreen = false
let resize: ResizeObserver | undefined
let visibility: IntersectionObserver | undefined
let reduceMotion: MediaQueryList | undefined

type Pose = [x: number, y: number, angle: number]

function cornerRadius() {
  return Math.min(radius, width / 2, height / 2)
}

/** A point on a corner arc centred at (cx, cy), a fraction `f` of the way
    round from angle `from` (deg), facing along the arc. */
function corner(cx: number, cy: number, from: number, f: number): Pose {
  const angle = from + 90 * f
  const rad = (angle * Math.PI) / 180
  const r = cornerRadius()
  return [cx + r * Math.cos(rad), cy + r * Math.sin(rad), angle + 90]
}

/** The pose at distance `d` along the rounded rectangle, clockwise from the
    end of the top-left corner. */
function poseAt(d: number): Pose {
  const w = width, h = height, r = cornerRadius()
  const top = w - 2 * r, side = h - 2 * r, arc = (Math.PI * r) / 2
  const segments: [number, (t: number) => Pose][] = [
    [top, t => [r + t, 0, 0]],
    [arc, t => corner(w - r, r, -90, arc ? t / arc : 0)],
    [side, t => [w, r + t, 90]],
    [arc, t => corner(w - r, h - r, 0, arc ? t / arc : 0)],
    [top, t => [w - r - t, h, 180]],
    [arc, t => corner(r, h - r, 90, arc ? t / arc : 0)],
    [side, t => [0, h - r - t, 270]],
    [arc, t => corner(r, r, 180, arc ? t / arc : 0)]
  ]
  let rest = ((d % perimeter()) + perimeter()) % perimeter()
  for (const [length, at] of segments) {
    if (rest <= length) return at(rest)
    rest -= length
  }
  return [r, 0, 0]
}

function perimeter() {
  const r = cornerRadius()
  return Math.max(1, 2 * (width + height) - 8 * r + 2 * Math.PI * r)
}

/** How alive a blob is right now, 0..1: two sines at unrelated rates
    multiplied, so its swells never settle into an obvious loop. */
function pulse([f1, f2, phase]: readonly number[], t: number) {
  const a = 0.5 + 0.5 * Math.sin(2 * Math.PI * f1! * t + phase!)
  const b = 0.5 + 0.5 * Math.sin(2 * Math.PI * f2! * t + phase! * 1.7)
  return a * (0.45 + 0.55 * b)
}

function place() {
  blobEls.value.forEach((el, i) => {
    const blob = BLOBS[i % BLOBS.length]!
    const [x, y, angle] = poseAt(travelled + blob.ahead)
    const live = pulse(blob.rhythm, clock)
    // Height is the reach into the card, capped so even the tallest blob
    // (66px, half of it inside) stays under ~23px plus blur and clear of the
    // text behind the card's padding; width breathes a little with it.
    const reach = 0.25 + 0.45 * live
    const spread = 0.85 + 0.25 * live
    el.style.transform = `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px) translate(-50%, -50%) rotate(${angle.toFixed(1)}deg) scale(${spread.toFixed(3)}, ${reach.toFixed(3)})`
    el.style.opacity = (0.45 + 0.55 * live).toFixed(3)
  })
}

function tick(now: number) {
  // Clamp the step so a stalled tab does not jump the comet across the card.
  const step = Math.min(now - last, 100) / 1000
  last = now
  clock += step
  travelled = (travelled + SPEED * step) % perimeter()
  place()
  frame = requestAnimationFrame(tick)
}

function sync() {
  cancelAnimationFrame(frame)
  frame = 0
  if (reduceMotion?.matches) {
    travelled = perimeter() * STILL_AT
    place()
    return
  }
  if (props.active && onScreen && width > 0) {
    last = performance.now()
    frame = requestAnimationFrame(tick)
  }
}

function measure() {
  const el = root.value
  if (!el) return
  width = el.clientWidth
  height = el.clientHeight
  radius = parseFloat(getComputedStyle(el).borderTopLeftRadius) || 0
  place()
}

onMounted(() => {
  const el = root.value
  if (!el) return
  reduceMotion = window.matchMedia('(prefers-reduced-motion: reduce)')
  reduceMotion.addEventListener('change', sync)
  measure()
  resize = new ResizeObserver(() => {
    measure()
    sync()
  })
  resize.observe(el)
  visibility = new IntersectionObserver(([entry]) => {
    onScreen = !!entry?.isIntersecting
    sync()
  })
  visibility.observe(el)
})

// Keep moving through the fade-out, then stop.
let stopTimer: ReturnType<typeof setTimeout> | undefined
watch(() => props.active, (active) => {
  clearTimeout(stopTimer)
  if (active) sync()
  else stopTimer = setTimeout(sync, 900)
})

onBeforeUnmount(() => {
  cancelAnimationFrame(frame)
  clearTimeout(stopTimer)
  resize?.disconnect()
  visibility?.disconnect()
  reduceMotion?.removeEventListener('change', sync)
})
</script>

<template>
  <div
    ref="root"
    data-border-beam
    :data-active="active ? '' : undefined"
  >
    <slot />
    <span
      v-for="layer in layers"
      :key="layer"
      :data-border-beam-layer="layer"
      aria-hidden="true"
    >
      <span
        v-for="n in BLOBS.length"
        :key="n"
        ref="blobEls"
        data-border-beam-blob
      />
    </span>
  </div>
</template>

<style>
/* Unscoped on purpose: the dark-theme rules hang off Nuxt's `html.dark`, and
   a scoped `:global(.dark) …` would drop the rest of the selector. Every hook
   is a `data-border-beam*` attribute or a `border-beam` name instead. */

@property --border-beam-hue {
  syntax: '<angle>';
  initial-value: 0deg;
  inherits: true;
}

[data-border-beam] {
  --border-beam-glow: 0.7;
  --border-beam-stroke: 0.95;
  --border-beam-saturate: 1.25;
  --border-beam-blend: normal;

  position: relative;
  isolation: isolate;
  overflow: hidden;
  animation: border-beam-hue 9s ease-in-out infinite alternate;
}

.dark [data-border-beam] {
  --border-beam-glow: 0.8;
  --border-beam-stroke: 1;
  --border-beam-saturate: 1.15;
  --border-beam-blend: plus-lighter;
}

[data-border-beam-layer] {
  position: absolute;
  inset: 0;
  z-index: 1;
  border-radius: inherit;
  pointer-events: none;
  mix-blend-mode: var(--border-beam-blend);
  opacity: 0;
  transition: opacity 0.5s ease;
}

[data-border-beam-layer='glow'] {
  filter: blur(9px) hue-rotate(var(--border-beam-hue)) saturate(var(--border-beam-saturate));
}

/* Only the outer 1px ring of the stroke layer shows. Its padding does not
   move the blobs: they are placed against the padding box's corner. */
[data-border-beam-layer='stroke'] {
  padding: 1px;
  filter: hue-rotate(var(--border-beam-hue)) saturate(var(--border-beam-saturate)) brightness(1.15);
  -webkit-mask: linear-gradient(#fff 0 0) content-box, linear-gradient(#fff 0 0);
  -webkit-mask-composite: xor;
  mask: linear-gradient(#fff 0 0) content-box, linear-gradient(#fff 0 0);
  mask-composite: exclude;
}

[data-border-beam][data-active] > [data-border-beam-layer='glow'] {
  opacity: var(--border-beam-glow);
  transition-duration: 0.8s;
}

[data-border-beam][data-active] > [data-border-beam-layer='stroke'] {
  opacity: var(--border-beam-stroke);
  transition-duration: 0.8s;
}

/* Each blob is a soft ellipse whose centre the script keeps on the border
   line, turned to face along it, and stretched in and out of the card: half
   is clipped outside, half bleeds in. */
[data-border-beam-blob] {
  position: absolute;
  top: 0;
  left: 0;
  width: var(--border-beam-w);
  height: var(--border-beam-h);
  border-radius: 50%;
  background: radial-gradient(closest-side, var(--border-beam-c), transparent);
  will-change: transform, opacity;
}

/* Head: the bright cyan tip of the logo. */
[data-border-beam-blob]:nth-child(1) {
  --border-beam-c: rgb(120 220 255);
  --border-beam-w: 130px;
  --border-beam-h: 44px;
}

/* Logo cyan. */
[data-border-beam-blob]:nth-child(2) {
  --border-beam-c: rgb(62 191 253);
  --border-beam-w: 150px;
  --border-beam-h: 60px;
}

/* A mint shimmer. */
[data-border-beam-blob]:nth-child(3) {
  --border-beam-c: rgb(30 220 190 / 0.85);
  --border-beam-w: 140px;
  --border-beam-h: 52px;
}

/* Logo blue. */
[data-border-beam-blob]:nth-child(4) {
  --border-beam-c: rgb(63 139 253);
  --border-beam-w: 170px;
  --border-beam-h: 66px;
}

/* Logo indigo. */
[data-border-beam-blob]:nth-child(5) {
  --border-beam-c: rgb(81 107 253);
  --border-beam-w: 170px;
  --border-beam-h: 62px;
}

/* A violet shimmer. */
[data-border-beam-blob]:nth-child(6) {
  --border-beam-c: rgb(130 90 255 / 0.9);
  --border-beam-w: 160px;
  --border-beam-h: 54px;
}

/* Tail: the logo's deep blue, fading out. */
[data-border-beam-blob]:nth-child(7) {
  --border-beam-c: rgb(45 94 233 / 0.7);
  --border-beam-w: 180px;
  --border-beam-h: 44px;
}

/* On the dark surface the tip burns nearly white, like the original. */
.dark [data-border-beam-blob]:nth-child(1) {
  --border-beam-c: rgb(210 245 255);
}

/* A small drift either way keeps the colours alive without leaving the
   logo's blues. */
@keyframes border-beam-hue {
  from { --border-beam-hue: -14deg; }
  to { --border-beam-hue: 14deg; }
}

@media (prefers-reduced-motion: reduce) {
  [data-border-beam] {
    animation-play-state: paused;
  }
}
</style>
