<script setup lang="ts">
/**
 * What a payment looks like once it lands, drawn for the hero.
 *
 * The code is a real one: it points at this site's home page, so anyone who
 * scans it from the hero lands in the app rather than on a dead square. It is
 * generated in the browser because the address depends on where the page is
 * served from, and the pattern underneath keeps the card's shape until the
 * code is drawn.
 */
const { generate } = useSolanaQrCode()

/** The code is drawn in its own pixels, and the mark is placed in the same ones. */
const QR_SIZE = 280

const qrMarkup = ref<string | null>(null)

const qrCells = [
  0, 1, 1, 0, 1, 0, 1,
  1, 0, 1, 1, 0, 1, 0,
  1, 1, 0, 1, 1, 0, 1,
  0, 1, 1, 0, 1, 1, 0,
  1, 0, 1, 1, 0, 1, 1,
  1, 1, 0, 1, 0, 0, 1,
  0, 1, 1, 0, 1, 1, 0
]

onMounted(async () => {
  const origin = window.location.origin
  try {
    qrMarkup.value = await generate(`${origin}/`, { size: QR_SIZE })
  } catch {
    // A card that cannot draw the code keeps the pattern below instead.
    qrMarkup.value = null
  }
})

/**
 * The code with its middle cleared for the mark, and how wide the mark is
 * against it.
 *
 * The plate is a whole number of modules across and centred on the grid, so no
 * dot is left half covered by it: each one is either under the plate or clear
 * of it. The code is drawn at error correction level Q, which recovers ~25% of
 * it, and eleven modules across hides about 19% of the code's area.
 */
const qrPlate = computed(() => {
  const svg = qrMarkup.value
  if (!svg) return null
  const grid = readGrid(svg, QR_SIZE)
  const plate = grid ? coverBox(grid, QR_SIZE) : null
  if (!plate) return null
  return {
    markup: clearMiddle(svg, plate),
    share: plate.share,
    /** The mark is drawn at the plate's width, so its tile fills the clearing. */
    markSize: `${(plate.share * 100).toFixed(2)}%`
  }
})

/**
 * The mark is drawn once, when the card reaches the middle of the screen — not
 * while it sits below the fold, where nobody sees it play. It is mounted at
 * that moment, so its CSS animations start from the beginning, and it stays
 * drawn afterwards: scrolling away and back does not replay it.
 */
const markSlot = ref<HTMLElement | null>(null)
const markDue = ref(false)
let markObserver: IntersectionObserver | undefined

const watchForCentre = () => {
  const slot = markSlot.value
  if (!slot) return
  if (typeof IntersectionObserver === 'undefined') {
    markDue.value = true
    return
  }
  markObserver = new IntersectionObserver((entries) => {
    if (!entries.some(entry => entry.isIntersecting)) return
    markDue.value = true
    markObserver?.disconnect()
  }, { rootMargin: '-40% 0px -40% 0px' })
  markObserver.observe(slot)
}

/*
 * The code resolves out of its own pixels: a grid of paper-coloured squares
 * lifts off it a moment apart. The squares are an overlay on the finished SVG,
 * not a pixelated copy of it, so what is left when the animation ends is the
 * sharp code a camera reads — the effect is the reveal, never the picture.
 */
const PIXELS = 14
const REVEAL_MS = 1_200

const codeBox = ref<HTMLElement | null>(null)
const revealing = ref(false)
const revealOver = ref(false)
let revealTimer: ReturnType<typeof setTimeout> | undefined
let revealObserver: IntersectionObserver | undefined

/** A fixed scatter of delays: the same square is never late twice. */
const pixelDelays = computed(() =>
  Array.from({ length: PIXELS * PIXELS }, (_, index) => 80 + ((index * 2654435761) % 620))
)

function startReveal() {
  if (revealing.value || revealOver.value) return
  revealing.value = true
  revealTimer = setTimeout(() => {
    revealOver.value = true
  }, REVEAL_MS)
}

/** Plays once, when the code first comes into view — not while it is off screen. */
function watchForCode() {
  const box = codeBox.value
  if (!box) return
  if (typeof IntersectionObserver === 'undefined') {
    startReveal()
    return
  }
  revealObserver = new IntersectionObserver((entries) => {
    if (!entries.some(entry => entry.isIntersecting)) return
    startReveal()
    revealObserver?.disconnect()
  }, { threshold: 0.6 })
  revealObserver.observe(box)
}

// The code appears once it is generated, so both animations are watched from
// then: the centre of the card for the mark, the code's own box for the reveal.
watch(qrPlate, async (plate) => {
  if (!plate) return
  await nextTick()
  if (!markDue.value) watchForCentre()
  watchForCode()
})

onBeforeUnmount(() => {
  markObserver?.disconnect()
  revealObserver?.disconnect()
  clearTimeout(revealTimer)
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

      <div
        v-if="qrPlate"
        class="mx-auto w-fit max-w-full rounded-xl bg-white p-3"
      >
        <div
          ref="codeBox"
          class="relative aspect-square w-70 max-w-full"
        >
          <div
            class="h-full w-full [&_svg]:h-full [&_svg]:w-full"
            v-html="qrPlate.markup"
          />
          <!-- Drawn over the code and gone when done, so nothing pixelated is
               left where a camera has to read modules. A reader who asked for
               less motion gets the code straight away. -->
          <div
            v-if="revealing && !revealOver"
            class="pointer-events-none absolute inset-0 grid auto-rows-fr motion-reduce:hidden"
            aria-hidden="true"
            :style="{ gridTemplateColumns: `repeat(${PIXELS}, 1fr)` }"
          >
            <span
              v-for="(delay, index) in pixelDelays"
              :key="index"
              class="animate-pixel-clear bg-white"
              :style="{ animationDelay: `${delay}ms` }"
            />
          </div>
          <div
            ref="markSlot"
            class="pointer-events-none absolute inset-0 flex items-center justify-center"
          >
            <PayvandLogoDraw
              v-if="markDue"
              :size="qrPlate.markSize"
            />
          </div>
        </div>
      </div>
      <div
        v-else
        class="border-default grid grid-cols-7 gap-1 rounded-xl border p-2"
        aria-hidden="true"
      >
        <div
          v-for="(filled, index) in qrCells"
          :key="index"
          class="aspect-square rounded-[2px]"
          :class="filled ? 'bg-default' : 'bg-transparent'"
        />
      </div>
    </div>
  </UCard>
</template>
