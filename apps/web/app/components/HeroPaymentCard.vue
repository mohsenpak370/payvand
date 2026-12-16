<script setup lang="ts">
/**
 * What a payment looks like once it lands, drawn for the hero.
 *
 * The code is a real one: it points at this site's home page, so anyone who
 * scans it from the hero lands in the app rather than on a dead square. It is
 * generated in the browser because the address depends on where the page is
 * served from, so the paper it is printed on is drawn first, at its final size,
 * and the code arrives in it without the card changing shape.
 */
const { generate } = useSolanaQrCode()

/** The code is drawn in its own pixels, and the mark is placed in the same ones. */
const QR_SIZE = 280

const qrMarkup = ref<string | null>(null)
const qrFailed = ref(false)

/** Shown on the same paper only when the code cannot be drawn at all. */
const qrCells = [
  0, 1, 1, 0, 1, 0, 1,
  1, 0, 1, 1, 0, 1, 0,
  1, 1, 0, 1, 1, 0, 1,
  0, 1, 1, 0, 1, 1, 0,
  1, 0, 1, 1, 0, 1, 1,
  1, 1, 0, 1, 0, 0, 1,
  0, 1, 1, 0, 1, 1, 0
]

/**
 * The same typed options `PaymentQr` asks for: a rounded dot per module,
 * extra-rounded corners, level Q under the mark, and the quiet zone the module
 * grid is measured in.
 */
const QR_OPTIONS = {
  width: QR_SIZE,
  margin: QR_MARGIN,
  dotStyle: 'rounded' as const,
  cornerStyle: 'extra-rounded' as const,
  errorCorrectionLevel: 'Q' as const
}

onMounted(async () => {
  const origin = window.location.origin
  try {
    qrMarkup.value = await generate(`${origin}/`, QR_OPTIONS)
  } catch {
    qrMarkup.value = null
  }
  if (!qrPlate.value) qrFailed.value = true
})

/*
 * The code resolves out of its own pixels, after Magic UI's Pixel Image: paper
 * squares lift off it one by one in a random order, and the code, softened at
 * first, sharpens to full ink a beat later — the black-and-white stand-in for
 * that component's grayscale-to-colour step.
 *
 * The squares are cut on the code's module grid (`revealSquares`), so no dot is
 * ever half shown, and they lie over the finished SVG rather than being clipped
 * copies of it: what is left when they are gone is the sharp code a camera reads.
 */
const REVEAL_MODULES = 2
const PIXEL_FADE_MS = 700
const PIXEL_MAX_DELAY_MS = 1_200
const INK_DELAY_MS = 1_000
const INK_FADE_MS = 900
const REVEAL_MS = Math.max(PIXEL_MAX_DELAY_MS + PIXEL_FADE_MS, INK_DELAY_MS + INK_FADE_MS)

/**
 * The code with its middle cleared for the mark, how wide the mark is against
 * it, and the squares it is revealed through.
 *
 * The plate is a whole number of modules across and centred on the grid, so no
 * dot is left half covered by it: each one is either under the plate or clear
 * of it. The code is drawn at error correction level Q, which recovers ~25% of
 * it, and eleven modules across hides about 19% of the code's area.
 *
 * The generator's typed `logo` option draws a square image over the modules but
 * does not cut its clearing on that grid, so the plate stays the app's own.
 */
const qrPlate = computed(() => {
  const svg = qrMarkup.value
  if (!svg) return null
  const grid = readGrid(svg, QR_SIZE)
  const plate = grid ? coverBox(grid, QR_SIZE) : null
  if (!grid || !plate) return null
  return {
    markup: clearMiddle(svg, plate),
    share: plate.share,
    /** The mark is drawn at the plate's width, so its tile fills the clearing. */
    markSize: `${(plate.share * 100).toFixed(2)}%`,
    // Computed in the browser only, with the code, so random delays cannot mismatch hydration.
    squares: revealSquares(grid, REVEAL_MODULES).map(path => ({
      path,
      delay: Math.round(Math.random() * PIXEL_MAX_DELAY_MS)
    }))
  }
})

/**
 * The code is revealed as soon as it is drawn, on page load. The mark waits for
 * two things: the code being whole, and the card rising past the bottom third
 * of the screen — not while it sits below the fold, where nobody sees it play. It is
 * mounted at that moment, so its CSS animations start from the beginning, and
 * it stays drawn afterwards: scrolling away and back does not replay it.
 */
const codeBox = ref<HTMLElement | null>(null)
const inView = ref(false)
const lifting = ref(false)
const inked = ref(false)
const revealed = ref(false)
const markDue = computed(() => inView.value && revealed.value)
let centreObserver: IntersectionObserver | undefined
const revealTimers: ReturnType<typeof setTimeout>[] = []

onMounted(() => {
  const box = codeBox.value
  if (!box || typeof IntersectionObserver === 'undefined') {
    inView.value = true
    return
  }
  centreObserver = new IntersectionObserver((entries) => {
    if (!entries.some(entry => entry.isIntersecting)) return
    inView.value = true
    centreObserver?.disconnect()
  }, { rootMargin: '0px 0px -33.333% 0px' })
  centreObserver.observe(box)
})

watch(qrPlate, async (plate) => {
  if (!plate || lifting.value) return
  if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
    lifting.value = inked.value = revealed.value = true
    return
  }
  // The squares are painted covering the code first, so lifting them is a transition, not a jump.
  await nextTick()
  requestAnimationFrame(() => requestAnimationFrame(() => {
    lifting.value = true
    revealTimers.push(
      setTimeout(() => { inked.value = true }, INK_DELAY_MS),
      setTimeout(() => { revealed.value = true }, REVEAL_MS)
    )
  }))
})

onBeforeUnmount(() => {
  centreObserver?.disconnect()
  revealTimers.forEach(clearTimeout)
})
</script>

<template>
  <UCard class="shadow-lg shadow-primary/10">
    <div class="flex flex-col gap-4">
      <div class="flex items-center justify-between gap-3">
        <span class="text-muted text-xs">{{ $t('home.hero.card.example') }}</span>
        <UBadge
          color="success"
          variant="subtle"
          size="sm"
          icon="i-lucide-circle-check"
        >
          {{ $t('home.hero.card.paid') }}
        </UBadge>
      </div>

      <div class="flex items-start justify-between gap-4">
        <div class="min-w-0">
          <p class="truncate text-sm font-medium">
            {{ $t('home.hero.card.memo') }}
          </p>
          <p class="text-muted mt-2 text-xs">
            {{ $t('home.hero.card.code') }}
            <span class="text-default ms-1 font-mono tracking-widest">PV7K2XQ4</span>
          </p>
        </div>
        <div class="shrink-0 text-end">
          <p class="text-2xl font-semibold tabular-nums">
            4.50
          </p>
          <p class="text-muted text-xs">
            USDC
          </p>
        </div>
      </div>

      <!-- The paper is drawn at its final size from the first paint, so the code
           arrives inside it rather than resizing the card. -->
      <div class="border-default mx-auto w-fit max-w-full rounded-xl border bg-white p-3">
        <div
          ref="codeBox"
          class="relative aspect-square w-70 max-w-full"
        >
          <template v-if="qrPlate">
            <div
              class="h-full w-full transition-opacity ease-[cubic-bezier(0.4,0,0.2,1)] motion-reduce:opacity-100 [&_svg]:h-full [&_svg]:w-full"
              :class="inked ? 'opacity-100' : 'opacity-40'"
              :style="{ transitionDuration: `${INK_FADE_MS}ms` }"
              v-html="qrPlate.markup"
            />
            <!-- Gone once the code is whole, so nothing is left over the modules a
                 camera reads. A reader who asked for less motion gets the code
                 straight away. -->
            <svg
              v-if="!revealed"
              class="pointer-events-none absolute inset-0 h-full w-full motion-reduce:hidden"
              :viewBox="`0 0 ${QR_SIZE} ${QR_SIZE}`"
              shape-rendering="crispEdges"
              aria-hidden="true"
            >
              <path
                v-for="(square, index) in qrPlate.squares"
                :key="index"
                :d="square.path"
                fill="white"
                class="transition-opacity ease-out"
                :style="{
                  opacity: lifting ? 0 : 1,
                  transitionDelay: `${square.delay}ms`,
                  transitionDuration: `${PIXEL_FADE_MS}ms`
                }"
              />
            </svg>
            <div class="pointer-events-none absolute inset-0 flex items-center justify-center">
              <PayvandLogoDraw
                v-if="markDue"
                :size="qrPlate.markSize"
              />
            </div>
          </template>
          <div
            v-else-if="qrFailed"
            class="grid h-full w-full grid-cols-7 gap-1"
            aria-hidden="true"
          >
            <div
              v-for="(filled, index) in qrCells"
              :key="index"
              class="aspect-square rounded-[2px]"
              :class="filled ? 'bg-neutral-900' : 'bg-transparent'"
            />
          </div>
        </div>
      </div>
    </div>
  </UCard>
</template>
