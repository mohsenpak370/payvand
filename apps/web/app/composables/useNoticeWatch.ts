import { useAuthState } from './auth/session'
import { useAppNotices } from './useAppNotices'
import type { ProgressBadge, ProgressResponse } from './useProfileProgress'
import {
  NOTIFICATION_ICONS,
  notificationCopy,
  resetNotificationWatch,
  useNotifications
} from './useNotifications'
import { BADGE_ART } from '~/utils/badges'

const POLL_MS = 15_000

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

  let timer: ReturnType<typeof setInterval> | undefined
  let running = false
  let progressUser: string | null = null
  let earnedBadges: Map<string, number | null> | null = null

  function stop() {
    if (timer) {
      clearInterval(timer)
      timer = undefined
    }
  }

  function reset() {
    progressUser = null
    earnedBadges = null
    resetNotificationWatch()
    clearNotices()
  }

  async function checkProgress() {
    if (!user.value) return
    const currentUser = user.value.id
    try {
      const answer = await $fetch<ProgressResponse>(`${base}/api/me/progress`, {
        headers: authHeaders()
      })
      if (user.value?.id !== currentUser) return
      if (progressUser !== currentUser || earnedBadges === null) {
        progressUser = currentUser
        earnedBadges = new Map(
          answer.badges
            .filter(badge => badge.earned)
            .map(badge => [badge.key, badge.awarded_at])
        )
        return
      }
      const next = new Map<string, number | null>()
      for (const badge of answer.badges) {
        if (!badge.earned) continue
        next.set(badge.key, badge.awarded_at)
        const before = earnedBadges.get(badge.key)
        if (before === undefined || (badge.awarded_at !== null && before !== badge.awarded_at)) {
          showBadgeNotice(badge)
        }
      }
      earnedBadges = next
    } catch {
      // A failed poll is quiet; the next one tries again.
    }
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

  async function checkNotifications() {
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
  }

  async function poll() {
    if (typeof window === 'undefined' || !token.value || !user.value || running) return
    running = true
    try {
      await Promise.all([checkNotifications(), checkProgress()])
    } finally {
      running = false
    }
  }

  function start() {
    stop()
    reset()
    void poll()
    timer = setInterval(() => void poll(), POLL_MS)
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
