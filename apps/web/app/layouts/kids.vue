<script setup lang="ts">
import {
  kidsBadgesPath,
  kidsHomePath,
  kidsLearnPath,
  kidsParentsPath,
  kidsPracticePath
} from '#shared/kids'
import { useTransactionSounds } from '~/composables/useTransactionSounds'

/**
 * The whole chrome of kids mode: every link in it stays under /kids, and the exit
 * button is the only way out (plan 0035).
 */
const { t, locale, locales, setLocale } = useI18n()
const route = useRoute()
const { profile, points, level, reward, exitAsked, exit } = useKidsMode()
const { badgeLook } = useKidsLessons()
const { enabled: soundsEnabled, setEnabled: setSoundsEnabled, playNotice } = useTransactionSounds()

type LocaleCode = Parameters<typeof setLocale>[0]
const language = computed<LocaleCode>({
  get: () => locale.value as LocaleCode,
  set: next => setLocale(next)
})
const languages = computed(() => locales.value.map(entry => ({
  label: entry.name ?? entry.code,
  value: entry.code
})))

const tabs = computed(() => [
  { to: kidsHomePath(), icon: 'i-lucide-house', label: t('kids.nav.home') },
  { to: kidsLearnPath(), icon: 'i-lucide-book-open', label: t('kids.nav.learn') },
  { to: kidsPracticePath(), icon: 'i-lucide-wallet', label: t('kids.nav.practice') },
  { to: kidsBadgesPath(), icon: 'i-lucide-award', label: t('kids.nav.badges') }
])
const isActive = (to: string) =>
  to === kidsHomePath() ? route.path === to : route.path.startsWith(to)

const leaving = ref(false)
const exitFailed = ref(false)
const confettiRun = ref(0)

/** A new badge gets confetti; a lab reward rings the badge marimba, a lesson rings its own pass bell. */
watch(reward, (next) => {
  if (!next) return
  confettiRun.value += 1
  if (!next.badges.some(badge => badge.startsWith('lesson-'))) void playNotice('badge')
})

/** Nothing is saved before the first screen is filled in, so nothing to confirm. */
async function askExit() {
  exitFailed.value = false
  if (profile.value) exitAsked.value = true
  else await navigateTo('/')
}

async function confirmExit() {
  if (leaving.value) return
  leaving.value = true
  exitFailed.value = false
  try {
    await exit()
    await navigateTo('/')
  } catch {
    exitFailed.value = true
  } finally {
    leaving.value = false
  }
}

const rewardOpen = computed({
  get: () => reward.value !== null,
  set: (open) => {
    if (!open) reward.value = null
  }
})
</script>

<template>
  <div class="flex min-h-svh flex-col">
    <header class="border-default bg-default/90 sticky top-0 z-40 border-b backdrop-blur">
      <UContainer class="flex flex-col gap-2 py-2">
        <div class="flex flex-wrap items-center gap-2">
          <NuxtLink
            :to="kidsHomePath()"
            class="focus-visible:outline-3 outline-primary/25 me-auto flex items-center gap-2 rounded-md"
          >
            <img
              src="/logo.png"
              alt=""
              width="356"
              height="368"
              class="h-9 w-auto shrink-0"
            >
            <span
              class="text-lg font-bold"
              :class="{ 'max-sm:sr-only': profile }"
            >{{ $t('kids.title') }}</span>
          </NuxtLink>
          <UButton
            v-if="profile"
            :to="kidsBadgesPath()"
            color="primary"
            variant="soft"
            icon="i-lucide-star"
            :label="$t('kids.points', { points })"
            :aria-label="`${$t(`kids.levels.${level.level.key}`)}, ${$t('kids.points', { points })}`"
          />
          <KidsThemeToggle />
          <UButton
            color="neutral"
            variant="outline"
            icon="i-lucide-log-out"
            :label="$t('kids.exit')"
            @click="askExit"
          />
        </div>
        <nav
          v-if="profile"
          :aria-label="$t('kids.nav.label')"
          class="grid grid-cols-4 gap-1"
        >
          <NuxtLink
            v-for="tab in tabs"
            :key="tab.to"
            :to="tab.to"
            :aria-current="isActive(tab.to) ? 'page' : undefined"
            class="focus-visible:outline-3 outline-primary/25 flex min-h-12 flex-col items-center justify-center gap-0.5 rounded-lg px-1 text-center text-xs font-semibold sm:flex-row sm:gap-2 sm:text-sm"
            :class="isActive(tab.to) ? 'bg-primary/10 text-primary' : 'text-muted hover:bg-elevated'"
          >
            <UIcon
              :name="tab.icon"
              class="size-5 shrink-0"
            />
            {{ tab.label }}
          </NuxtLink>
        </nav>
      </UContainer>
    </header>

    <p class="bg-warning/10 px-4 py-2 text-center text-sm">
      <strong>{{ $t('kids.testMoney') }}</strong>
      {{ $t('kids.testMoneyNote') }}
    </p>

    <main class="flex-1">
      <UContainer class="max-w-3xl py-6">
        <slot />
      </UContainer>
    </main>

    <footer class="border-default flex flex-wrap items-center justify-center gap-3 border-t px-4 py-4">
      <UButton
        :to="kidsParentsPath()"
        color="neutral"
        variant="link"
        icon="i-lucide-users"
        :label="$t('kids.parents.title')"
      />
      <UButton
        color="neutral"
        variant="outline"
        :icon="soundsEnabled ? 'i-lucide-volume-2' : 'i-lucide-volume-x'"
        :label="soundsEnabled ? $t('kids.sound.on') : $t('kids.sound.off')"
        :aria-pressed="soundsEnabled"
        @click="setSoundsEnabled(!soundsEnabled)"
      />
      <USelect
        v-model="language"
        :items="languages"
        icon="i-lucide-languages"
        :aria-label="$t('kids.language')"
      />
    </footer>

    <UModal
      v-model:open="exitAsked"
      :title="$t('kids.exitConfirmTitle')"
      :description="$t('kids.exitConfirmBody')"
    >
      <template
        v-if="exitFailed"
        #body
      >
        <UAlert
          color="error"
          variant="subtle"
          icon="i-lucide-circle-alert"
          :title="$t('kids.exitFailed')"
        />
      </template>
      <template #footer>
        <div class="flex w-full flex-col gap-2 sm:flex-row">
          <UButton
            size="xl"
            block
            :label="$t('kids.exitStay')"
            @click="exitAsked = false"
          />
          <UButton
            size="xl"
            block
            color="error"
            variant="outline"
            :loading="leaving"
            :label="$t('kids.exitDelete')"
            @click="confirmExit"
          />
        </div>
      </template>
    </UModal>

    <UModal
      v-model:open="rewardOpen"
      :title="$t('kids.reward.title')"
      :description="$t('kids.reward.points', { points: reward?.points ?? 0 })"
    >
      <template #body>
        <ul class="flex flex-col gap-4">
          <li
            v-for="badge in reward?.badges ?? []"
            :key="badge"
            class="flex items-center gap-4"
          >
            <KidsBadge
              :emoji="badgeLook(badge).emoji"
              earned
            />
            <span class="text-lg font-semibold">{{ badgeLook(badge).title }}</span>
            <KidsShareButton
              class="ms-auto"
              :title="badgeLook(badge).title"
              :text="$t('kids.share.badgeMessage', { badge: badgeLook(badge).title })"
              :label="$t('kids.share.share')"
            />
          </li>
        </ul>
        <p
          v-if="reward?.level"
          class="mt-4 text-lg font-semibold"
        >
          {{ $t('kids.reward.level', { level: $t(`kids.levels.${reward.level.key}`) }) }}
        </p>
      </template>
      <template #footer>
        <UButton
          size="xl"
          block
          :label="$t('kids.reward.close')"
          @click="rewardOpen = false"
        />
      </template>
    </UModal>

    <KidsConfetti
      v-if="confettiRun"
      :key="confettiRun"
      @done="confettiRun = 0"
    />
  </div>
</template>
