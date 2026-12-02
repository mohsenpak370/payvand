<script setup lang="ts">
import type { AdminUser } from '~/composables/useAdminApi'
import { adminDate } from '~/utils/adminFormat'

const props = defineProps<{
  rows: AdminUser[]
  busy: boolean
}>()

const emit = defineEmits<{
  delete: [row: AdminUser]
  deleteMany: [rows: AdminUser[]]
}>()

/** The ids ticked on this page; a new page drops what it no longer shows. */
const selected = ref<string[]>([])

const chosen = computed(() => props.rows.filter(row => selected.value.includes(row.id)))
const allChosen = computed(() => props.rows.length > 0 && chosen.value.length === props.rows.length)

watch(() => props.rows, (rows) => {
  const shown = new Set(rows.map(row => row.id))
  selected.value = selected.value.filter(id => shown.has(id))
})

function isChosen(id: string): boolean {
  return selected.value.includes(id)
}

function toggle(id: string, on: boolean) {
  selected.value = on
    ? [...new Set([...selected.value, id])]
    : selected.value.filter(value => value !== id)
}

function toggleAll(on: boolean) {
  selected.value = on ? props.rows.map(row => row.id) : []
}

function removeChosen() {
  if (!chosen.value.length) return
  emit('deleteMany', chosen.value)
}
</script>

<template>
  <!-- The confirm for a batch names the count once, not once per account. -->
  <div
    v-if="chosen.length"
    class="mb-3 flex flex-wrap items-center justify-between gap-2 text-sm"
  >
    <span class="text-muted">{{ $t('admin.users.selected', { count: chosen.length }) }}</span>
    <UButton
      icon="i-lucide-trash-2"
      color="error"
      variant="subtle"
      size="xs"
      :label="$t('admin.users.deleteSelected')"
      :loading="busy"
      @click="removeChosen"
    />
  </div>

  <!--
    The table keeps a readable minimum width and scrolls sideways inside the
    card, so its columns never stretch the page on a phone.
  -->
  <div class="overflow-x-auto">
    <table class="w-full min-w-[34rem] text-sm">
      <thead>
        <tr class="border-b text-start text-muted">
          <th class="w-8 py-2 pe-3">
            <UCheckbox
              :model-value="allChosen ? true : chosen.length ? 'indeterminate' : false"
              :aria-label="$t('admin.users.selectAll')"
              :disabled="busy"
              @update:model-value="toggleAll($event === true)"
            />
          </th>
          <th class="py-2 pe-3 font-medium">
            {{ $t('admin.users.account') }}
          </th>
          <th class="py-2 pe-3 font-medium">
            {{ $t('admin.users.signedUp') }}
          </th>
          <th class="py-2 pe-3 text-right font-medium">
            {{ $t('admin.users.sessions') }}
          </th>
          <th class="py-2 pe-3 text-right font-medium">
            {{ $t('admin.users.codes') }}
          </th>
          <th class="py-2 text-right font-medium">
            {{ $t('admin.users.actions') }}
          </th>
        </tr>
      </thead>
      <tbody>
        <tr
          v-for="row in rows"
          :key="row.id"
          class="border-b last:border-0"
        >
          <td class="py-2 pe-3">
            <UCheckbox
              :model-value="isChosen(row.id)"
              :aria-label="row.email"
              :disabled="busy"
              @update:model-value="toggle(row.id, $event === true)"
            />
          </td>
          <td class="py-2 pe-3">
            <div>{{ row.email }}</div>
            <div
              v-if="row.wallet"
              class="text-muted text-xs"
            >
              {{ row.wallet }}
            </div>
          </td>
          <td class="py-2 pe-3 whitespace-nowrap text-muted">
            {{ adminDate(row.created_at) }}
          </td>
          <td class="py-2 pe-3 text-right">
            {{ row.sessions }}
          </td>
          <td class="py-2 pe-3 text-right">
            {{ row.codes }}
          </td>
          <td class="py-2 text-right">
            <UButton
              icon="i-lucide-trash-2"
              color="error"
              variant="subtle"
              size="xs"
              :label="$t('admin.users.delete')"
              :loading="busy"
              @click="emit('delete', row)"
            />
          </td>
        </tr>
      </tbody>
    </table>
  </div>
</template>
