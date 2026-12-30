<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue'
import type { ProgressBadge, ProgressResponse } from '~/composables/useProfileProgress'
import { rankArt } from '~/utils/ranks'
import { BADGE_ART, BADGE_GROUPS, type BadgeRarity, badgeActions, badgeGroup, badgeRarity } from '~/utils/badges'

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

const RARITY_COLORS: Record<BadgeRarity, 'neutral' | 'info' | 'primary' | 'warning'> = {
  common: 'neutral',
  uncommon: 'info',
  rare: 'primary',
  legendary: 'warning'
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

/** The badges of each section present in this answer, in the page order. */
const groups = computed(() => {
  const badges = props.progress?.badges ?? []
  return BADGE_GROUPS
    .map(key => ({ key, badges: badges.filter(badge => badgeGroup(badge.key) === key) }))
    .filter(group => group.badges.length > 0)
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

function rarityLabel(badge: ProgressBadge) {
  return t(`profile.progress.rarities.${badgeRarity(badge.key)}`)
}

function rarityColor(badge: ProgressBadge) {
  return RARITY_COLORS[badgeRarity(badge.key)]
}

const selectedBadge = ref<ProgressBadge | null>(null)
const shareState = ref<'' | 'copied' | 'failed'>('')
let shareReset: ReturnType<typeof setTimeout> | undefined

const badgeOpen = computed({
  get: () => selectedBadge.value !== null,
  set: (open: boolean) => {
    if (!open) {
      selectedBadge.value = null
      shareState.value = ''
      clearTimeout(shareReset)
    }
  }
})

function openBadge(badge: ProgressBadge) {
  selectedBadge.value = badge
  shareState.value = ''
}

function shareMessage(badge: ProgressBadge) {
  return badge.earned
    ? t('profile.progress.shareEarned', { badge: badgeName(badge), rarity: rarityLabel(badge) })
    : t('profile.progress.shareUnearned', { badge: badgeName(badge), rarity: rarityLabel(badge) })
}

function isAbortError(error: unknown) {
  return error instanceof DOMException && error.name === 'AbortError'
}

async function shareBadge() {
  const badge = selectedBadge.value
  if (!badge || !badge.earned) return
  const text = shareMessage(badge)
  const url = typeof window === 'undefined' ? '' : window.location.origin
  shareState.value = ''
  try {
    if (typeof navigator !== 'undefined' && typeof navigator.share === 'function') {
      await navigator.share({ title: badgeName(badge), text, url })
      return
    }
  } catch (error) {
    if (isAbortError(error)) return
  }
  try {
    await navigator.clipboard.writeText(`${text} ${url}`)
    shareState.value = 'copied'
  } catch {
    shareState.value = 'failed'
  }
  clearTimeout(shareReset)
  shareReset = setTimeout(() => {
    shareState.value = ''
  }, 2_500)
}

onBeforeUnmount(() => clearTimeout(shareReset))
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
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div class="flex items-center gap-3">
            <img
              v-if="rankArt(progress.level.key)"
              :src="rankArt(progress.level.key)"
              alt=""
              width="44"
              height="44"
              class="size-11 shrink-0"
            >
            <div class="flex flex-col text-start">
              <span class="text-xs font-medium text-muted">
                {{ $t('profile.progress.level', { number: progress.level.number }) }}
              </span>
              <span class="text-xl font-semibold">
                {{ levelTitle }}
              </span>
            </div>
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

      <div class="flex flex-col gap-3">
        <h3 class="text-sm font-semibold">
          {{ $t('profile.progress.badgesTitle') }}
        </h3>
        <div
          v-for="group in groups"
          :key="group.key"
          class="flex flex-col gap-2"
        >
          <h4 class="text-xs font-semibold uppercase tracking-wide text-muted">
            {{ $t(`profile.progress.groups.${group.key}`) }}
          </h4>
          <ul class="grid gap-3 sm:grid-cols-2">
            <li
              v-for="badge in group.badges"
              :key="badge.key"
              class="min-w-0"
            >
              <button
                type="button"
                class="focus-visible:outline-3 outline-primary/25 flex w-full min-w-0 items-center gap-3 rounded-xl border border-default p-3 text-start transition-colors hover:bg-elevated/60"
                :class="badge.earned ? 'bg-elevated/60' : ''"
                :aria-label="$t('profile.progress.badgeDetails', { badge: badgeName(badge) })"
                @click="openBadge(badge)"
              >
                <span
                  v-if="BADGE_ART[badge.key]"
                  class="relative size-16 shrink-0"
                >
                  <img
                    :src="BADGE_ART[badge.key]"
                    alt=""
                    width="64"
                    height="64"
                    class="size-full"
                    :class="badge.earned ? '' : 'grayscale opacity-50'"
                  >
                  <!-- The badge's own art is the mask, so the light crosses the medal and not the box around it. -->
                  <span
                    v-if="badge.earned"
                    data-shine
                    aria-hidden="true"
                    class="pointer-events-none absolute inset-0 overflow-hidden mask-contain mask-center mask-no-repeat before:absolute before:inset-0 before:animate-badge-shine before:bg-linear-110 before:from-transparent before:from-30% before:via-white/70 before:to-transparent before:to-70% motion-reduce:hidden"
                    :style="{ maskImage: `url(${BADGE_ART[badge.key]})` }"
                  />
                </span>
                <UIcon
                  v-else
                  :name="badge.earned ? 'i-lucide-badge-check' : 'i-lucide-circle-dashed'"
                  class="size-16 shrink-0"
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
              </button>
            </li>
          </ul>
        </div>
      </div>
    </div>

    <UModal
      v-model:open="badgeOpen"
      :title="selectedBadge ? badgeName(selectedBadge) : ''"
      :description="selectedBadge ? badgeRule(selectedBadge) : undefined"
      :ui="{ content: 'sm:max-w-md' }"
    >
      <template #body>
        <div
          v-if="selectedBadge"
          class="flex flex-col items-center gap-4 text-center"
        >
          <div class="flex size-56 items-center justify-center rounded-2xl bg-elevated p-4">
            <img
              v-if="BADGE_ART[selectedBadge.key]"
              :src="BADGE_ART[selectedBadge.key]"
              :alt="badgeName(selectedBadge)"
              width="224"
              height="224"
              class="size-full object-contain"
              :class="selectedBadge.earned ? '' : 'grayscale opacity-50'"
            >
            <UIcon
              v-else
              :name="selectedBadge.earned ? 'i-lucide-badge-check' : 'i-lucide-circle-dashed'"
              class="size-28"
              :class="selectedBadge.earned ? 'text-success' : 'text-muted'"
            />
          </div>

          <div class="flex flex-wrap items-center justify-center gap-2 text-sm">
            <span class="text-muted">{{ $t('profile.progress.rarity') }}</span>
            <UBadge
              :label="rarityLabel(selectedBadge)"
              :color="rarityColor(selectedBadge)"
              variant="subtle"
              size="sm"
            />
            <UBadge
              v-if="selectedBadge.earned"
              :label="$t('profile.progress.earned')"
              color="success"
              variant="subtle"
              size="sm"
            />
            <UBadge
              v-else
              :label="$t('profile.progress.inProgress')"
              color="neutral"
              variant="subtle"
              size="sm"
            />
          </div>

          <span
            v-if="selectedBadge.earned"
            class="text-sm font-medium text-success"
          >
            {{ earnedText(selectedBadge) }}
          </span>
          <span
            v-else
            class="text-sm tabular-nums text-muted"
          >
            {{ $t('profile.progress.count', { progress: selectedBadge.progress, target: selectedBadge.target }) }}
          </span>

          <BadgeNftClaim
            v-if="selectedBadge.earned"
            :key="selectedBadge.key"
            :badge="selectedBadge.key"
            @leave="badgeOpen = false"
          />

          <!-- Closed on the way out: the link may be another tab of this page. -->
          <div
            v-if="!selectedBadge.earned && badgeActions(selectedBadge.key).length"
            class="flex flex-wrap items-center justify-center gap-2"
          >
            <UButton
              v-for="action in badgeActions(selectedBadge.key)"
              :key="action.to"
              :to="action.to"
              :label="$t(action.labelKey)"
              trailing-icon="i-lucide-arrow-right"
              :ui="{ trailingIcon: 'rtl:rotate-180' }"
              @click="badgeOpen = false"
            />
          </div>
        </div>
      </template>

      <template #footer>
        <div class="flex w-full flex-wrap items-center justify-end gap-2">
          <span
            v-if="shareState === 'copied'"
            class="text-xs text-success"
            aria-live="polite"
          >
            {{ $t('profile.progress.shareCopied') }}
          </span>
          <span
            v-else-if="shareState === 'failed'"
            class="text-xs text-error"
            aria-live="polite"
          >
            {{ $t('profile.progress.shareFailed') }}
          </span>
          <UButton
            :label="$t('profile.progress.share')"
            icon="i-lucide-share-2"
            :variant="selectedBadge?.earned ? 'solid' : 'subtle'"
            :disabled="!selectedBadge?.earned"
            @click="shareBadge"
          />
          <UButton
            :label="$t('common.close')"
            color="neutral"
            variant="ghost"
            @click="badgeOpen = false"
          />
        </div>
      </template>
    </UModal>
  </UCard>
</template>
