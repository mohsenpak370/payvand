<script setup lang="ts">
import type { ProgressBadge, ProgressResponse } from '~/composables/useProfileProgress'

/**
 * The account's private level and badges. Rewards are cosmetic: they change no
 * fee, price or limit, and the card says so. A failed read is its own quiet
 * error with a retry, so the rest of the profile keeps working.
 */
const props = defineProps<{
  progress: ProgressResponse | null
  loading: boolean
  failure: string
}>()

const emit = defineEmits<{
  retry: []
}>()

const { t } = useI18n()

/**
 * Hand-drawn badge art, one file per badge key under `public/badges/`. A badge
 * without art yet keeps its check icon.
 */
const BADGE_ART: Partial<Record<string, string>> = {
  wallet_ready: '/badges/wallet-ready.svg',
  open_for_business: '/badges/open-for-business.svg',
  menu_ready: '/badges/menu-ready.svg',
  code_maker: '/badges/code-maker.svg',
  first_payment: '/badges/first-payment.svg',
  regular_payer: '/badges/regular-payer.svg',
  hundred_payer: '/badges/hundred-payer.svg',
  thousand_payer: '/badges/thousand-payer.svg',
  first_sale: '/badges/first-sale.svg',
  busy_counter: '/badges/busy-counter.svg',
  refund_given: '/badges/refund-given.svg',
  early_adopter: '/badges/early-adopter.svg'
}

const levelTitle = computed(() => props.progress
  ? t(`profile.progress.levels.${props.progress.level.key}`)
  : '')

const nextLevel = computed(() => props.progress?.level.next ?? null)

const nextTitle = computed(() => nextLevel.value
  ? t(`profile.progress.levels.${nextLevel.value.key}`)
  : '')

/** XP inside the current level and the share toward the next one. */
const bar = computed(() => {
  const p = props.progress
  if (!p) return { current: 0, needed: 0, percent: 0 }
  const next = p.level.next
  if (!next) return { current: p.xp, needed: p.xp, percent: 100 }
  const needed = Math.max(1, next.min_xp - p.level.min_xp)
  const current = Math.max(0, Math.min(needed, p.xp - p.level.min_xp))
  return { current, needed, percent: Math.round((current / needed) * 100) }
})

const barLabel = computed(() => {
  if (!props.progress) return ''
  if (!nextLevel.value) return t('profile.progress.topLevel')
  return t('profile.progress.toNext', {
    current: bar.value.current,
    needed: bar.value.needed,
    level: nextTitle.value
  })
})

function badgeName(badge: ProgressBadge) {
  return t(`profile.progress.badges.${badge.key}.name`)
}

function badgeRule(badge: ProgressBadge) {
  return t(`profile.progress.badges.${badge.key}.rule`)
}

function earnedText(badge: ProgressBadge) {
  return badge.awarded_at !== null
    ? t('profile.progress.earnedOn', { date: formatDate(badge.awarded_at) })
    : t('profile.progress.earned')
}
</script>

<template>
  <UCard class="min-w-0">
    <template #header>
      <div class="flex flex-col gap-1">
        <h2 class="text-base font-semibold">
          {{ $t('profile.progress.title') }}
        </h2>
        <p class="text-sm text-muted">
          {{ $t('profile.progress.description') }}
        </p>
      </div>
    </template>

    <p
      v-if="loading"
      class="py-4 text-center text-sm text-muted"
    >
      {{ $t('profile.progress.loading') }}
    </p>

    <UAlert
      v-else-if="failure"
      color="error"
      variant="subtle"
      icon="i-lucide-circle-alert"
      :title="$t('profile.progress.errorTitle')"
      :description="failure"
      :actions="[{
        label: $t('profile.progress.retry'),
        icon: 'i-lucide-rotate-cw',
        color: 'neutral',
        variant: 'soft',
        size: 'sm',
        onClick: () => emit('retry')
      }]"
    />

    <div
      v-else-if="progress"
      class="flex flex-col gap-5"
    >
      <div class="flex flex-col gap-2">
        <div class="flex flex-wrap items-baseline justify-between gap-2">
          <div class="flex flex-col text-start">
            <span class="text-xs font-medium text-muted">
              {{ $t('profile.progress.level', { number: progress.level.number }) }}
            </span>
            <span class="text-xl font-semibold">
              {{ levelTitle }}
            </span>
          </div>
          <span class="text-sm font-medium tabular-nums">
            {{ $t('profile.progress.totalXp', { xp: progress.xp }) }}
          </span>
        </div>

        <div
          class="h-2 w-full overflow-hidden rounded-full bg-elevated"
          role="progressbar"
          :aria-label="barLabel"
          :aria-valuemin="0"
          :aria-valuemax="bar.needed"
          :aria-valuenow="bar.current"
        >
          <div
            class="h-full rounded-full bg-primary motion-safe:transition-[inline-size] motion-safe:duration-500 motion-reduce:transition-none"
            :style="{ inlineSize: `${bar.percent}%` }"
          />
        </div>
        <p class="text-xs text-muted">
          {{ barLabel }}
        </p>
      </div>

      <div class="flex flex-col gap-2">
        <h3 class="text-sm font-semibold">
          {{ $t('profile.progress.badgesTitle') }}
        </h3>
        <ul class="grid gap-3 sm:grid-cols-2">
          <li
            v-for="badge in progress.badges"
            :key="badge.key"
            class="flex min-w-0 items-start gap-3 rounded-xl border border-default p-3"
            :class="badge.earned ? 'bg-elevated/60' : ''"
          >
            <img
              v-if="BADGE_ART[badge.key]"
              :src="BADGE_ART[badge.key]"
              alt=""
              width="36"
              height="36"
              class="size-9 shrink-0"
              :class="badge.earned ? '' : 'grayscale opacity-50'"
            >
            <UIcon
              v-else
              :name="badge.earned ? 'i-lucide-badge-check' : 'i-lucide-circle-dashed'"
              class="mt-0.5 size-5 shrink-0"
              :class="badge.earned ? 'text-success' : 'text-muted'"
            />
            <div class="flex min-w-0 flex-col gap-0.5 text-start">
              <span class="text-sm font-medium">{{ badgeName(badge) }}</span>
              <span class="text-xs text-muted">{{ badgeRule(badge) }}</span>
              <span
                v-if="badge.earned"
                class="text-xs font-medium text-success"
              >
                {{ earnedText(badge) }}
              </span>
              <span
                v-else
                class="text-xs tabular-nums text-muted"
              >
                {{ $t('profile.progress.count', { progress: badge.progress, target: badge.target }) }}
              </span>
            </div>
          </li>
        </ul>
      </div>
    </div>
  </UCard>
</template>
