import { useAuthState } from './auth/session'
import { useAppNotices } from './useAppNotices'
import type { ProgressBadge, ProgressResponse } from './useProfileProgress'
import {
  NOTIFICATION_ICONS,
  notificationCopy,
  resetNotificationWatch,
  useNotifications
} from './useNotifications'
import { useTransactionSounds } from './useTransactionSounds'
import { BADGE_ART } from '~/utils/badges'

const POLL_MS = 60_000

/** The running watcher's check; there is one, in the app's notice stack. */
let checkNow: (() => void) | undefined

/** Checks now, for something that may just have earned a badge. */
export function askForNoticeCheck(): void {
  checkNow?.()
}

/**
 * Watches while the app is open: polls for new internal notifications and
 * newly earned achievement badges, then shows a small top-right message.
 */
export function useNoticeWatch() {
  const base = useRuntimeConfig().public.apiBase as string
  const { t } = useI18n()
  const { user, token } = useAuthState()
  const route = useRoute()
  const { pollNewNotifications } = useNotifications()
  const { push, clear: clearNotices } = useAppNotices()
  const { playNotice } = useTransactionSounds()

  let timer: ReturnType<typeof setInterval> | undefined
  let running = false
  /** Asked for during a check, whose reads may have been too early to see it. */
  let again = false
  let progressUser: string | null = null
  let earnedBadges: Map<string, number | null> | null = null

  function stop() {
    if (timer) {
      clearInterval(timer)
      timer = undefined
    }
    checkNow = undefined
  }

  function reset() {
    progressUser = null
    earnedBadges = null
    resetNotificationWatch()
    clearNotices()
  }

  /** Answers how many new badges it showed. */
  async function checkProgress(): Promise<number> {
    let shown = 0
    if (!user.value) return shown
    const currentUser = user.value.id
    try {
      const answer = await $fetch<ProgressResponse>(`${base}/api/me/progress`, {
        headers: authHeaders()
      })
      if (user.value?.id !== currentUser) return shown
      if (progressUser !== currentUser || earnedBadges === null) {
        progressUser = currentUser
        earnedBadges = new Map(
          answer.badges
            .filter(badge => badge.earned)
            .map(badge => [badge.key, badge.awarded_at])
        )
        return shown
      }
      const next = new Map<string, number | null>()
      for (const badge of answer.badges) {
        if (!badge.earned) continue
        next.set(badge.key, badge.awarded_at)
        const before = earnedBadges.get(badge.key)
        if (before === undefined || (badge.awarded_at !== null && before !== badge.awarded_at)) {
          showBadgeNotice(badge)
          shown += 1
        }
      }
      earnedBadges = next
    } catch {
      // A failed poll is quiet; the next one tries again.
    }
    return shown
  }

  function showBadgeNotice(badge: ProgressBadge) {
    const badgeName = t(`profile.progress.badges.${badge.key}.name`)
    push({
      kicker: t('notices.achievementTitle'),
      title: badgeName,
      body: t('notices.achievementBody', { badge: badgeName }),
      image: BADGE_ART[badge.key],
      icon: 'i-lucide-badge-check',
      to: '/profile?tab=progress'
    })
  }

  /** Answers how many new notifications it showed. */
  async function checkNotifications(): Promise<number> {
    const fresh = await pollNewNotifications()
    for (const item of fresh) {
      const copy = notificationCopy(item, t)
      push({
        kicker: t('notices.notificationTitle'),
        title: copy.title,
        body: copy.body,
        icon: NOTIFICATION_ICONS[item.kind] ?? 'i-lucide-bell',
        to: '/notifications'
      })
    }
    return fresh.length
  }

  async function poll() {
    if (typeof window === 'undefined' || !token.value || !user.value || running) return
    running = true
    try {
      const [notifications, badges] = await Promise.all([checkNotifications(), checkProgress()])
      // One sound per check, however many cards it raised. A sale can bring a
      // notification and a badge together, and the badge is the rarer news.
      if (badges) void playNotice('badge')
      else if (notifications) void playNotice('notification')
    } finally {
      running = false
      if (again) {
        again = false
        void poll()
      }
    }
  }

  function start() {
    stop()
    reset()
    timer = setInterval(() => void poll(), POLL_MS)
    checkNow = () => {
      if (running) again = true
      else void poll()
    }
    // A check still out for the last account is followed by one for this one,
    // so the badges it already has are known before it earns another.
    checkNow()
  }

  watch(
    () => [user.value?.id ?? null, token.value] as const,
    ([id, value]) => {
      if (typeof window !== 'undefined' && id && value) {
        start()
      } else {
        stop()
        reset()
      }
    },
    { immediate: true }
  )

  watch(
    () => route.fullPath,
    () => {
      if (timer) void poll()
    }
  )

  onBeforeUnmount(stop)
}
