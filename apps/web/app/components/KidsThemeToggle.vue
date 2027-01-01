<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue'

/** A day-and-night switch for kids mode: it sets the device theme with a little bounce. */
const colorMode = useColorMode()
const isDark = computed(() => colorMode.value === 'dark')

const bouncing = ref(false)
let bounce: ReturnType<typeof setTimeout> | undefined

function toggle() {
  colorMode.preference = isDark.value ? 'light' : 'dark'
  bouncing.value = true
  clearTimeout(bounce)
  bounce = setTimeout(() => {
    bouncing.value = false
  }, 450)
}

onBeforeUnmount(() => clearTimeout(bounce))
</script>

<template>
  <button
    type="button"
    role="switch"
    :aria-checked="isDark"
    :aria-label="$t('kids.theme.label')"
    class="focus-visible:outline-3 outline-primary/25 flex shrink-0 cursor-pointer items-center gap-2 rounded-full border-2 px-2 py-1.5 transition-colors"
    :class="isDark ? 'border-indigo-400/60 bg-indigo-950' : 'border-sky-300 bg-sky-100'"
    @click="toggle"
  >
    <span
      class="relative flex h-8 w-16 items-center rounded-full px-1 transition-colors"
      :class="isDark ? 'bg-indigo-900' : 'bg-sky-200'"
    >
      <span
        aria-hidden="true"
        class="pointer-events-none absolute inset-0 flex items-center justify-around px-2 transition-opacity duration-300"
        :class="isDark ? 'opacity-100' : 'opacity-0'"
      >
        <span class="size-1 rounded-full bg-white/80" />
        <span class="size-1.5 -translate-y-1 rounded-full bg-yellow-200/90" />
        <span class="size-1 translate-y-1 rounded-full bg-white/70" />
      </span>
      <span
        class="relative flex size-6 items-center justify-center rounded-full bg-white text-base shadow-sm transition-transform duration-300"
        :class="isDark ? 'translate-x-8' : 'translate-x-0'"
      >
        <span
          aria-hidden="true"
          :class="bouncing ? 'kids-theme-bounce' : ''"
        >{{ isDark ? '🌙' : '☀️' }}</span>
      </span>
    </span>
    <span
      class="text-sm font-bold"
      :class="isDark ? 'text-indigo-100' : 'text-sky-900'"
    >{{ isDark ? $t('kids.theme.night') : $t('kids.theme.day') }}</span>
  </button>
</template>

<style scoped>
.kids-theme-bounce {
  display: inline-block;
  animation: kids-theme-bounce 420ms ease-in-out;
}

@keyframes kids-theme-bounce {
  0%,
  100% {
    transform: translateY(0) scale(1) rotate(0deg);
  }
  35% {
    transform: translateY(-5px) scale(1.25) rotate(-12deg);
  }
  70% {
    transform: translateY(0) scale(0.95) rotate(8deg);
  }
}

@media (prefers-reduced-motion: reduce) {
  .kids-theme-bounce {
    animation: none;
  }
}
</style>
