import { useAuthState } from './auth/session'

export interface AppNotification {
  id: string
  kind: 'payment' | 'allowance' | 'admin'
  title: string
  body: string
  url: string
  created_at: number
  read_at: number | null
}

interface NotificationsPage {
  items: AppNotification[]
  unread: number
}

export const NOTIFICATION_ICONS: Record<string, string> = {
  payment: 'i-lucide-receipt',
  allowance: 'i-lucide-wallet',
  admin: 'i-lucide-megaphone'
}

type Translator = (key: string) => string

/** Internal payment and allowance notices use the app's current language. */
export function notificationCopy(item: AppNotification, t: Translator) {
  if (item.kind === 'payment') {
    return { title: t('notifications.paymentReceived'), body: item.body }
  }
  if (item.kind === 'allowance') {
    return {
      title: t('notifications.allowanceResetTitle'),
      body: t('notifications.allowanceResetBody')
    }
  }
  return { title: item.title, body: item.body }
}

const unreadCount = ref(0)
const notificationItems = ref<AppNotification[]>([])
let seenIds: Set<string> | null = null
let seenForUser: string | null = null
/**
 * Changes on both sides of every "mark as read". A list read that overlaps one
 * may still say unread, so its answer is dropped and the next poll asks again.
 */
let writes = 0

/** Clears the seen baseline when the account changes or signs out. */
export function resetNotificationWatch() {
  seenIds = null
  seenForUser = null
  unreadCount.value = 0
  notificationItems.value = []
}

/** In-app notifications for the signed-in account and the shared bell count. */
export function useNotifications() {
  const base = useRuntimeConfig().public.apiBase
  const { token, user } = useAuthState()

  const items = notificationItems
  const unread = computed(() => unreadCount.value)
  const loading = shallowRef(false)
  const failure = shallowRef('')

  async function fetchPage() {
    return await $fetch<NotificationsPage>(`${base}/api/me/notifications`, {
      headers: authHeaders()
    })
  }

  async function refresh() {
    if (typeof window === 'undefined' || !token.value) {
      unreadCount.value = 0
      return
    }
    const session = token.value
    const startedAt = writes
    loading.value = true
    failure.value = ''
    try {
      const page = await fetchPage()
      if (token.value !== session || writes !== startedAt) return
      items.value = page.items
      unreadCount.value = page.unread
    } catch (error) {
      if (token.value !== session) return
      failure.value = apiErrorMessage(error, 'Could not load notifications.')
    } finally {
      loading.value = false
    }
  }

  /**
   * Polls the list for the bell count and returns notifications that arrived
   * since the first read. The first read only sets the baseline.
   */
  async function pollNewNotifications(): Promise<AppNotification[]> {
    if (typeof window === 'undefined' || !token.value || !user.value) {
      resetNotificationWatch()
      return []
    }
    const session = token.value
    const currentUser = user.value.id
    const startedAt = writes
    try {
      const page = await fetchPage()
      if (token.value !== session || user.value?.id !== currentUser || writes !== startedAt) return []
      unreadCount.value = page.unread
      items.value = page.items
      if (seenForUser !== currentUser || seenIds === null) {
        seenForUser = currentUser
        seenIds = new Set(page.items.map(item => item.id))
        return []
      }
      const fresh = page.items.filter(item => !seenIds!.has(item.id) && !item.read_at)
      for (const item of page.items) seenIds.add(item.id)
      return fresh.reverse()
    } catch {
      return []
    }
  }

  async function write(url: string) {
    writes += 1
    try {
      await $fetch(url, { method: 'POST', headers: authHeaders() })
    } finally {
      writes += 1
    }
  }

  async function markRead(id: string) {
    const target = items.value.find(item => item.id === id)
    if (!target || target.read_at) return
    await write(`${base}/api/me/notifications/${encodeURIComponent(id)}/read`)
    target.read_at = Math.floor(Date.now() / 1000)
    unreadCount.value = Math.max(0, unreadCount.value - 1)
  }

  async function markAllRead() {
    if (unreadCount.value === 0 && !items.value.some(item => !item.read_at)) return
    await write(`${base}/api/me/notifications/read-all`)
    const now = Math.floor(Date.now() / 1000)
    for (const item of items.value) {
      if (!item.read_at) item.read_at = now
    }
    unreadCount.value = 0
  }

  return {
    items,
    unread,
    loading,
    failure,
    refresh,
    pollNewNotifications,
    markRead,
    markAllRead
  }
}
