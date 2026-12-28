import type { AdminUser } from './useAdminApi'

const PICKER_LIMIT = 50

/** Admin custom internal notifications: pick accounts or every account, then send. */
export function useAdminNotifications() {
  const { t } = useI18n()
  const api = useAdminApi()

  const search = shallowRef('')
  const users = ref<AdminUser[]>([])
  const usersLoading = shallowRef(false)
  const selected = ref<string[]>([])
  const allUsers = shallowRef(false)
  const busy = shallowRef(false)
  const failure = shallowRef('')
  const sentCount = shallowRef<number | null>(null)
  const loaded = shallowRef(false)

  async function searchUsers(query = search.value) {
    search.value = query
    usersLoading.value = true
    failure.value = ''
    try {
      const page = await api.fetchUsers(query.trim() || undefined, PICKER_LIMIT, 0)
      users.value = page.items
      loaded.value = true
    } catch (error) {
      failure.value = apiErrorMessage(error, t('admin.notifications.loadFailure'))
    } finally {
      usersLoading.value = false
    }
  }

  function loadUsers() {
    if (!loaded.value) void searchUsers()
  }

  function toggleUser(id: string, checked: boolean) {
    sentCount.value = null
    const without = selected.value.filter(value => value !== id)
    selected.value = checked ? [...without, id] : without
  }

  function setAllUsers(value: boolean) {
    sentCount.value = null
    allUsers.value = value
  }

  function selectShown() {
    sentCount.value = null
    const merged = new Set(selected.value)
    for (const user of users.value) merged.add(user.id)
    selected.value = [...merged]
  }

  function clearSelected() {
    sentCount.value = null
    selected.value = []
  }

  async function send(payload: { title: string, body: string, url: string }) {
    failure.value = ''
    sentCount.value = null
    if (!payload.title.trim() || !payload.body.trim()) {
      failure.value = t('admin.notifications.required')
      return
    }
    if (!allUsers.value && selected.value.length === 0) {
      failure.value = t('admin.notifications.chooseAccount')
      return
    }
    if (allUsers.value) {
      const confirmed = window.confirm(t('admin.notifications.allConfirm'))
      if (!confirmed) return
    }
    busy.value = true
    try {
      const result = await api.sendNotification({
        title: payload.title.trim(),
        body: payload.body.trim(),
        url: payload.url.trim() || undefined,
        all_users: allUsers.value,
        user_ids: allUsers.value ? [] : selected.value
      })
      sentCount.value = result.sent
      selected.value = []
    } catch (error) {
      failure.value = apiErrorMessage(error, t('admin.notifications.sendFailure'))
    } finally {
      busy.value = false
    }
  }

  return {
    search,
    users,
    usersLoading,
    selected,
    allUsers,
    busy,
    failure,
    sentCount,
    searchUsers,
    loadUsers,
    toggleUser,
    setAllUsers,
    selectShown,
    clearSelected,
    send
  }
}
