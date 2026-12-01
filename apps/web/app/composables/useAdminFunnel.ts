import type { AdminFunnel } from './useAdminApi'

/**
 * The admin page's funnel card: one read, three ranges, and the totals the card
 * shows. The default is a week, which is the shortest range that still shows a
 * weekend, and the longest a quarter, which is the API's own cap.
 */
export function useAdminFunnel() {
  const api = useAdminApi()

  const days = ref<7 | 30 | 90>(7)
  const funnel = ref<AdminFunnel | null>(null)
  const loading = ref(false)
  const failure = ref('')

  async function load(range: 7 | 30 | 90 = days.value) {
    days.value = range
    loading.value = true
    failure.value = ''
    try {
      funnel.value = await api.fetchFunnel(range)
    } catch (error) {
      failure.value = apiErrorMessage(error, appT('admin.funnelLoadFailure'))
    } finally {
      loading.value = false
    }
  }

  /** The range's totals, which is what the tiles show. */
  const totals = computed(() => {
    const zero = {
      invoices: 0,
      shopInvoices: 0,
      prepared: 0,
      settled: 0,
      failed: 0,
      expired: 0
    }
    for (const day of funnel.value?.days ?? []) {
      zero.invoices += day.invoices
      zero.shopInvoices += day.shop_invoices
      zero.prepared += day.prepared
      zero.settled += day.settled
      zero.failed += day.failed
      zero.expired += day.expired
    }
    return zero
  })

  onMounted(() => {
    if (!funnel.value) void load()
  })

  return { days, funnel, loading, failure, totals, load }
}
