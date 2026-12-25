/** One level as the progress endpoint returns it. */
interface ProgressLevel {
  number: number
  key: string
  min_xp: number
}

/** One badge with its state and progress toward its target. */
export interface ProgressBadge {
  key: string
  earned: boolean
  awarded_at: number | null
  progress: number
  target: number
}

/** The signed-in account's private XP, level and badges. */
export interface ProgressResponse {
  xp: number
  level: ProgressLevel & { next: ProgressLevel | null }
  badges: ProgressBadge[]
}

/**
 * The profile's progress card reads the account's own XP, level and badges.
 * A failed read clears the card's data and shows a retry, without touching
 * the rest of the profile.
 */
export function useProfileProgress() {
  const base = useRuntimeConfig().public.apiBase as string
  const { t } = useI18n()
  const progress = ref<ProgressResponse | null>(null)
  const progressLoading = ref(false)
  const progressError = ref('')

  /** Bumped by every read, so an answer for an older one is dropped. */
  let generation = 0

  async function refreshProgress() {
    const run = ++generation
    progressLoading.value = true
    progressError.value = ''
    try {
      const answer = await $fetch<ProgressResponse>(`${base}/api/me/progress`, {
        headers: authHeaders()
      })
      if (run !== generation) return
      progress.value = answer
    } catch {
      if (run !== generation) return
      progress.value = null
      progressError.value = t('profile.progress.error')
    } finally {
      if (run === generation) progressLoading.value = false
    }
  }

  onMounted(refreshProgress)

  return { progress, progressLoading, progressError, refreshProgress }
}
