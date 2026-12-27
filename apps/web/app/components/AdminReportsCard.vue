<script setup lang="ts">
import type { AdminReport, RecordPage } from '~/composables/useAdminApi'
import { adminDate } from '~/utils/adminFormat'

/**
 * Shop reports: what visitors sent about shops, with the shop, its owner and
 * the reporter when they were signed in. One table, searchable and paged; a
 * report is removed once the admin has acted on it or found it bad.
 */
const props = defineProps<{
  reports: RecordPage<AdminReport> | null
  search: string
  loading: boolean
  failure: string
  busy: boolean
}>()

const emit = defineEmits<{
  refresh: []
  search: [query: string]
  previous: []
  next: []
  remove: [report: AdminReport]
}>()

const { t } = useI18n()

const query = ref(props.search)
watch(() => props.search, (value) => {
  query.value = value
})

const pageFrom = computed(() => (props.reports?.total ? props.reports.offset + 1 : 0))
const pageTo = computed(() =>
  props.reports ? Math.min(props.reports.offset + props.reports.limit, props.reports.total) : 0
)

/** "1 report" / "2 reports", in whatever forms the locale defines. */
function reportCount(count: number) {
  return t('admin.reports.count', { count }, count)
}
</script>

<template>
  <UCard class="min-w-0">
    <template #header>
      <div class="flex flex-col gap-3">
        <AdminCardHeader
          :title="$t('admin.reports.title')"
          :subtitle="reports ? reportCount(reports.total) : $t('admin.reports.fallback')"
          :loading="loading"
          @refresh="emit('refresh')"
        />
        <form
          class="flex gap-2"
          @submit.prevent="emit('search', query)"
        >
          <UInput
            v-model="query"
            class="min-w-0 flex-1"
            :placeholder="$t('admin.reports.searchPlaceholder')"
            icon="i-lucide-search"
          />
          <UButton
            type="submit"
            :label="$t('admin.users.search')"
            :loading="loading"
          />
        </form>
      </div>
    </template>

    <UAlert
      v-if="failure"
      class="mb-4"
      color="error"
      variant="subtle"
      icon="i-lucide-circle-alert"
      :title="$t('admin.reports.errorTitle')"
      :description="failure"
    />

    <p
      v-if="loading && !reports"
      class="py-6 text-center text-sm text-muted"
    >
      {{ $t('common.loading') }}
    </p>
    <p
      v-else-if="reports && reports.items.length === 0"
      class="py-6 text-center text-sm text-muted"
    >
      {{ $t('admin.reports.empty') }}
    </p>

    <div
      v-else-if="reports"
      class="overflow-x-auto"
    >
      <table class="w-full min-w-[48rem] text-sm">
        <thead>
          <tr class="border-b text-start text-muted">
            <th class="py-2 pe-3 font-medium">
              {{ $t('admin.reports.created') }}
            </th>
            <th class="py-2 pe-3 font-medium">
              {{ $t('admin.reports.shop') }}
            </th>
            <th class="py-2 pe-3 font-medium">
              {{ $t('admin.reports.reason') }}
            </th>
            <th class="py-2 pe-3 font-medium">
              {{ $t('admin.reports.message') }}
            </th>
            <th class="py-2 pe-3 font-medium">
              {{ $t('admin.reports.reporter') }}
            </th>
            <th class="py-2 text-right font-medium">
              {{ $t('admin.users.actions') }}
            </th>
          </tr>
        </thead>
        <tbody>
          <tr
            v-for="report in reports.items"
            :key="report.id"
            class="border-b align-top last:border-0"
          >
            <td class="py-2 pe-3 whitespace-nowrap text-muted">
              {{ adminDate(report.created_at) }}
            </td>
            <td class="max-w-[12rem] py-2 pe-3">
              <p class="truncate font-medium">
                {{ report.shop || report.shop_id }}
              </p>
              <p class="truncate text-xs text-muted">
                {{ report.owner || '—' }}
              </p>
            </td>
            <td class="max-w-[9rem] py-2 pe-3">
              {{ $t(`shopReport.reasons.${report.reason}`) }}
            </td>
            <td class="max-w-[18rem] py-2 pe-3 break-words whitespace-pre-line">
              {{ report.message }}
            </td>
            <td class="max-w-[12rem] truncate py-2 pe-3">
              {{ report.reporter || '—' }}
            </td>
            <td class="py-2 text-right whitespace-nowrap">
              <UButton
                icon="i-lucide-trash-2"
                color="error"
                variant="ghost"
                size="sm"
                :disabled="busy"
                :aria-label="$t('admin.reports.deleteAria')"
                :title="$t('admin.reports.deleteAria')"
                @click="emit('remove', report)"
              />
            </td>
          </tr>
        </tbody>
      </table>
    </div>

    <div
      v-if="reports && reports.total > reports.limit"
      class="mt-4 flex flex-wrap items-center justify-between gap-3 text-sm text-muted"
    >
      <span>{{ $t('admin.reports.range', { from: pageFrom, to: pageTo, total: reports.total }) }}</span>
      <div class="flex gap-2">
        <UButton
          :label="$t('admin.users.previous')"
          color="neutral"
          variant="soft"
          size="sm"
          :disabled="reports.offset === 0 || loading"
          @click="emit('previous')"
        />
        <UButton
          :label="$t('admin.users.next')"
          color="neutral"
          variant="soft"
          size="sm"
          :disabled="pageTo >= reports.total || loading"
          @click="emit('next')"
        />
      </div>
    </div>
  </UCard>
</template>
