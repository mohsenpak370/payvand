export interface AppNotice {
  id: string
  kicker: string
  title: string
  body: string
  to: string
  image?: string
  icon?: string
}

const notices = ref<AppNotice[]>([])
const timers = new Map<string, ReturnType<typeof setTimeout>>()
const MAX_VISIBLE = 4
/** How long a card stays; its countdown bar runs for the same time. */
export const NOTICE_MS = 6_000

/** Small top-right message cards that close on their own after a few seconds. */
export function useAppNotices() {
  function dismiss(id: string) {
    const timer = timers.get(id)
    if (timer) {
      clearTimeout(timer)
      timers.delete(id)
    }
    notices.value = notices.value.filter(notice => notice.id !== id)
  }

  function push(notice: Omit<AppNotice, 'id'>) {
    const id = `${Date.now()}-${Math.random().toString(36).slice(2)}`
    notices.value.push({ ...notice, id })
    while (notices.value.length > MAX_VISIBLE) {
      dismiss(notices.value[0]!.id)
    }
    timers.set(id, setTimeout(() => dismiss(id), NOTICE_MS))
  }

  function clear() {
    for (const timer of timers.values()) clearTimeout(timer)
    timers.clear()
    notices.value = []
  }

  return { notices, push, dismiss, clear }
}
