import type { AdminReport, RecordPage } from './useAdminApi'
import { RECORD_PAGE_SIZE } from './useAdminRecords'

/**
 * Shop reports: visitors' complaints about shops, newest first. Its own read
 * and its own errors, like the waiting list, so a failure here never hides the
 * rest of the admin page.
 */
export function useAdminReports() {
  const { t } = useI18n()
  const api = useAdminApi()

  const reports = shallowRef<RecordPage<AdminReport> | null>(null)
  const reportsSearch = ref('')
  const reportsOffset = ref(0)
  const reportsLoading = shallowRef(false)
  const reportsFailure = shallowRef('')
  const reportsBusy = shallowRef(false)

  async function loadReports() {
    reportsFailure.value = ''
    reportsLoading.value = true
    try {
      reports.value = await api.fetchReports(reportsSearch.value.trim(), RECORD_PAGE_SIZE, reportsOffset.value)
    } catch (error) {
      reportsFailure.value = apiErrorMessage(error, t('admin.reports.loadFailure'))
    } finally {
      reportsLoading.value = false
    }
  }

  function searchReports(query: string) {
    reportsSearch.value = query
    reportsOffset.value = 0
    void loadReports()
  }

  function reportsPrevious() {
    reportsOffset.value = Math.max(0, reportsOffset.value - RECORD_PAGE_SIZE)
    void loadReports()
  }

  function reportsNext() {
    reportsOffset.value += RECORD_PAGE_SIZE
    void loadReports()
  }

  /** Deletes one report after the admin confirms, stepping back off an emptied page. */
  async function removeReport(report: AdminReport) {
    const shop = report.shop || report.shop_id
    const confirmed = window.confirm(t('admin.reports.deleteConfirm', { shop }))
    if (!confirmed) return

    reportsBusy.value = true
    try {
      await api.deleteReport(report.id)
      if (reports.value && reports.value.items.length === 1 && reportsOffset.value > 0) {
        reportsOffset.value = Math.max(0, reportsOffset.value - RECORD_PAGE_SIZE)
      }
      await loadReports()
    } catch (error) {
      reportsFailure.value = apiErrorMessage(error, t('admin.reports.deleteFailure'))
    } finally {
      reportsBusy.value = false
    }
  }

  return {
    reports,
    reportsSearch,
    reportsLoading,
    reportsFailure,
    reportsBusy,
    loadReports,
    searchReports,
    reportsPrevious,
    reportsNext,
    removeReport
  }
}
