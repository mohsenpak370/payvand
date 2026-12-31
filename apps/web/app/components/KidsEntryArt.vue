<script setup lang="ts">
/**
 * The picture on the home page's kids card: three smiling blocks in a chain, a
 * coin and a rocket. Decoration only, so it is hidden from screen readers, and it
 * holds still for people who ask for less motion.
 */
const BLOCKS = [
  { x: 40, fill: '#38bdf8', side: '#0284c7' },
  { x: 160, fill: '#facc15', side: '#ca8a04' },
  { x: 280, fill: '#fb7185', side: '#e11d48' }
] as const
const STARS = [
  { x: 34, y: 48, size: 1, fill: '#facc15' },
  { x: 222, y: 34, size: 0.7, fill: '#38bdf8' },
  { x: 372, y: 150, size: 0.8, fill: '#a78bfa' }
] as const
</script>

<template>
  <svg
    viewBox="0 0 400 300"
    aria-hidden="true"
    class="mx-auto h-auto w-full max-w-md"
  >
    <ellipse
      cx="200"
      cy="276"
      rx="180"
      ry="12"
      fill="#94a3b8"
      opacity=".25"
    />

    <path
      v-for="star in STARS"
      :key="star.x"
      :transform="`translate(${star.x} ${star.y}) scale(${star.size})`"
      d="M0-16 5-5 16-4 8 4 10 16 0 10-10 16-8 4-16-4-5-5Z"
      :fill="star.fill"
      stroke-linejoin="round"
    />

    <!-- The rocket, flying up and out of the corner. -->
    <g transform="translate(312 92) rotate(32)">
      <g data-move="float-late">
        <path
          data-move="flame"
          d="M-13 42Q-16 62 0 80 16 62 13 42Z"
          fill="#fb923c"
        />
        <path
          d="M-7 42Q-8 54 0 64 8 54 7 42Z"
          fill="#fde047"
        />
        <path
          d="M-22 14-40 42-18 38ZM22 14 40 42 18 38Z"
          fill="#e11d48"
        />
        <path
          d="M0-62C24-40 28-6 18 42H-18C-28-6-24-40 0-62Z"
          fill="#f8fafc"
          stroke="#cbd5e1"
          stroke-width="2"
        />
        <path
          d="M0-62C11-52 18-40 21-26H-21C-18-40-11-52 0-62Z"
          fill="#fb7185"
        />
        <circle
          r="12"
          cy="-4"
          fill="#38bdf8"
          stroke="#64748b"
          stroke-width="4"
        />
        <circle
          r="3"
          cx="-4"
          cy="-8"
          fill="#fff"
        />
      </g>
    </g>

    <!-- The coin, jumping over the blocks. -->
    <g transform="translate(128 98)">
      <g data-move="float">
        <path
          d="M-42 8Q-62 0-60-20M42 8Q60 14 66 0"
          fill="none"
          stroke="#b45309"
          stroke-width="6"
          stroke-linecap="round"
        />
        <circle
          r="44"
          cx="3"
          cy="4"
          fill="#d97706"
        />
        <circle
          r="44"
          fill="#fbbf24"
        />
        <circle
          r="35"
          fill="none"
          stroke="#f59e0b"
          stroke-width="4"
        />
        <path
          d="M-24-22Q-14-33 0-34"
          fill="none"
          stroke="#fef3c7"
          stroke-width="5"
          stroke-linecap="round"
        />
        <g fill="#422006">
          <circle
            cx="-13"
            cy="-5"
            r="5"
          />
          <circle
            cx="13"
            cy="-5"
            r="5"
          />
          <path d="M-14 7H14Q12 24 0 24-12 24-14 7Z" />
        </g>
        <path
          d="M-7 20Q0 13 7 20 4 24 0 24-4 24-7 20Z"
          fill="#fb7185"
        />
      </g>
    </g>

    <!-- The chain between the blocks, then the blocks. -->
    <path
      d="M128 228H153M248 228H273"
      stroke="#64748b"
      stroke-width="10"
      stroke-linecap="round"
      stroke-dasharray="0 12"
    />
    <g
      v-for="block in BLOCKS"
      :key="block.x"
      :transform="`translate(${block.x} 188)`"
    >
      <rect
        y="6"
        width="80"
        height="80"
        rx="18"
        :fill="block.side"
      />
      <rect
        width="80"
        height="78"
        rx="18"
        :fill="block.fill"
      />
      <g fill="#1e293b">
        <circle
          cx="27"
          cy="34"
          r="5"
        />
        <circle
          cx="53"
          cy="34"
          r="5"
        />
      </g>
      <path
        d="M29 48Q40 60 51 48"
        fill="none"
        stroke="#1e293b"
        stroke-width="4"
        stroke-linecap="round"
      />
      <g
        fill="#fff"
        opacity=".45"
      >
        <circle
          cx="17"
          cy="46"
          r="5"
        />
        <circle
          cx="63"
          cy="46"
          r="5"
        />
      </g>
    </g>
  </svg>
</template>

<style scoped>
@media (prefers-reduced-motion: no-preference) {
  [data-move^="float"] {
    animation: kids-float 3s ease-in-out infinite alternate;
  }

  [data-move="float-late"] {
    animation-delay: -1.5s;
  }

  [data-move="flame"] {
    animation: kids-flame 0.4s ease-in-out infinite alternate;
    transform-origin: 0 42px;
  }
}

@keyframes kids-float {
  from { transform: translateY(5px); }
  to { transform: translateY(-7px); }
}

@keyframes kids-flame {
  from { transform: scaleY(0.8); }
  to { transform: scaleY(1.1); }
}
</style>
