<script setup lang="ts">
import { onBeforeUnmount, onMounted } from 'vue'

/**
 * A short burst of paper for a new badge or a passed lesson. Decoration only,
 * so it is hidden from screen readers, and a device that asked for less motion
 * gets nothing at all.
 */
const emit = defineEmits<{ done: [] }>()

const COLORS = ['#39a1fb', '#facc15', '#fb7185', '#34d399', '#a78bfa', '#fb923c']
const COUNT = 44
const DONE_MS = 2_700

/** A fixed spread instead of Math.random, so the first paint is always the same. */
function spread(index: number, salt: number): number {
  const value = Math.sin((index + 1) * salt) * 10000
  return value - Math.floor(value)
}

const pieces = Array.from({ length: COUNT }, (_, index) => ({
  id: index,
  left: 4 + spread(index, 12.9898) * 92,
  delay: spread(index, 78.233) * 0.25,
  duration: 1.5 + spread(index, 37.719) * 0.9,
  drift: (spread(index, 45.164) - 0.5) * 220,
  spin: (spread(index, 93.989) - 0.5) * 1080,
  size: 7 + spread(index, 63.541) * 7,
  round: index % 5 === 0,
  color: COLORS[index % COLORS.length]!
}))

const reducedMotion = typeof window !== 'undefined'
  && typeof window.matchMedia === 'function'
  && window.matchMedia('(prefers-reduced-motion: reduce)').matches

let timer: ReturnType<typeof setTimeout> | undefined

onMounted(() => {
  if (reducedMotion) {
    emit('done')
    return
  }
  timer = setTimeout(() => emit('done'), DONE_MS)
})

onBeforeUnmount(() => clearTimeout(timer))
</script>

<template>
  <div
    v-if="!reducedMotion"
    aria-hidden="true"
    class="kids-confetti pointer-events-none fixed inset-0 z-[60] overflow-hidden"
  >
    <span
      v-for="piece in pieces"
      :key="piece.id"
      class="kids-confetti-piece"
      :style="{
        'left': `${piece.left}%`,
        '--confetti-color': piece.color,
        '--confetti-size': `${piece.size}px`,
        '--confetti-round': piece.round ? '9999px' : '2px',
        '--confetti-delay': `${piece.delay}s`,
        '--confetti-duration': `${piece.duration}s`,
        '--confetti-drift': `${piece.drift}px`,
        '--confetti-spin': `${piece.spin}deg`
      }"
    />
  </div>
</template>

<style scoped>
.kids-confetti-piece {
  position: absolute;
  top: -8vh;
  width: var(--confetti-size);
  height: calc(var(--confetti-size) * 1.6);
  border-radius: var(--confetti-round);
  background: var(--confetti-color);
  opacity: 0;
  animation: kids-confetti-fall var(--confetti-duration) cubic-bezier(0.2, 0.6, 0.35, 1)
    var(--confetti-delay) forwards;
}

@keyframes kids-confetti-fall {
  0% {
    transform: translate3d(0, 0, 0) rotate(0deg);
    opacity: 0;
  }
  8% {
    opacity: 1;
  }
  100% {
    transform: translate3d(var(--confetti-drift), 112vh, 0) rotate(var(--confetti-spin));
    opacity: 0;
  }
}

@media (prefers-reduced-motion: reduce) {
  .kids-confetti {
    display: none;
  }

  .kids-confetti-piece {
    animation: none;
  }
}
</style>
