import { useAuthState } from './auth/session'
import { askForNoticeCheck } from './useNoticeWatch'

/**
 * How long a page stays open before it counts as visited. It keeps a page that
 * was only passed through out of the count, and gives the badge watcher time to
 * learn what was already earned, so the badge this visit brings is news.
 */
export const VISIT_MS = 3_000
/** How long to wait before asking again about an allowance the API missed. */
const ALLOWANCE_RETRY_MS = 10_000

/** What this tab has already had recorded, as `<account>:<what>`. */
const recorded = new Set<string>()

/**
 * Tells the API about things toward a badge that only the browser sees: a page
 * was opened, or an allowance is there. Neither gives XP, and the API checks an
 * allowance on chain itself. Signed out, or on a failure, nothing happens; the
 * next visit tries again.
 */
function useReporter() {
  const base = useRuntimeConfig().public.apiBase as string
  const { user } = useAuthState()

  /** Answers whether the account has it now. */
  async function report(what: string, path: string, body?: Record<string, string>): Promise<boolean> {
    const account = user.value?.id
    if (!account) return false
    const key = `${account}:${what}`
    if (recorded.has(key)) return true
    try {
      const answer = await $fetch<{ recorded: boolean }>(`${base}/api/me/progress/${path}`, {
        method: 'POST',
        headers: authHeaders(),
        body
      })
      if (!answer.recorded) return false
      recorded.add(key)
      askForNoticeCheck()
      return true
    } catch {
      return false
    }
  }

  return { user, report }
}

/**
 * Counts a visit to the page `page` names: `terms`, `privacy` or
 * `learn/<slug>`. Follows the name, because one guide leads to the next without
 * leaving the component, and the account, because it is restored after load.
 */
export function usePageVisit(page: () => string) {
  const { user, report } = useReporter()
  let timer: ReturnType<typeof setTimeout> | undefined

  onMounted(() => {
    watch(
      () => [page(), user.value?.id] as const,
      ([name, account]) => {
        clearTimeout(timer)
        if (account) timer = setTimeout(() => void report(name, 'pages', { page: name }), VISIT_MS)
      },
      { immediate: true }
    )
  })
  onBeforeUnmount(() => clearTimeout(timer))
}

/**
 * Asks the API to look for the account's allowance once the page sees one. The
 * API may read a node that is a moment behind, so a miss is asked once more.
 */
export function useAllowanceReport(open: () => boolean) {
  const { user, report } = useReporter()
  let timer: ReturnType<typeof setTimeout> | undefined
  let gone = false

  onMounted(() => {
    watch(
      () => (open() ? user.value?.id : undefined),
      async (account) => {
        clearTimeout(timer)
        if (!account || await report('allowance', 'allowance') || gone) return
        timer = setTimeout(() => void report('allowance', 'allowance'), ALLOWANCE_RETRY_MS)
      },
      { immediate: true }
    )
  })
  onBeforeUnmount(() => {
    gone = true
    clearTimeout(timer)
  })
}
