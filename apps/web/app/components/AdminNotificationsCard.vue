<script setup lang="ts">
import type { AdminUser } from '~/composables/useAdminApi'
import { MAX_SEARCH_LENGTH } from '~/utils/inputLimits'

const props = defineProps<{
  search: string
  users: AdminUser[]
  usersLoading: boolean
  selected: string[]
  allUsers: boolean
  busy: boolean
  failure: string
  sentCount: number | null
}>()

const emit = defineEmits<{
  search: [query: string]
  toggle: [id: string, checked: boolean]
  allUsers: [checked: boolean]
  selectShown: []
  clearSelected: []
  send: [payload: { title: string, body: string, url: string }]
}>()

const query = ref(props.search)
const title = ref('')
const body = ref('')
const url = ref('')

watch(() => props.search, (value) => {
  query.value = value
})

watch(() => props.sentCount, (value) => {
  if (value !== null) {
    title.value = ''
    body.value = ''
    url.value = ''
  }
})

function submit() {
  emit('send', { title: title.value, body: body.value, url: url.value })
}
</script>

<template>
  <UCard class="min-w-0">
    <template #header>
      <div>
        <h2 class="font-semibold">
          {{ $t('admin.notifications.title') }}
        </h2>
        <p class="text-muted mt-0.5 text-sm">
          {{ $t('admin.notifications.description') }}
        </p>
      </div>
    </template>

    <form
      class="flex flex-col gap-5"
      @submit.prevent="submit"
    >
      <UAlert
        v-if="failure"
        color="error"
        variant="subtle"
        icon="i-lucide-circle-alert"
        :description="failure"
      />
      <UAlert
        v-else-if="sentCount !== null"
        color="success"
        variant="subtle"
        icon="i-lucide-check"
        :description="$t('admin.notifications.sent', { count: sentCount })"
      />

      <div class="flex flex-col gap-3">
        <UCheckbox
          :model-value="allUsers"
          :label="$t('admin.notifications.allUsers')"
          :disabled="busy"
          @update:model-value="emit('allUsers', $event === true)"
        />

        <template v-if="!allUsers">
          <div class="flex gap-2">
            <UInput
              v-model="query"
              :maxlength="MAX_SEARCH_LENGTH"
              class="min-w-0 flex-1"
              :placeholder="$t('admin.users.searchPlaceholder')"
              icon="i-lucide-search"
              @keydown.enter.prevent="emit('search', query)"
            />
            <UButton
              type="button"
              :label="$t('admin.users.search')"
              color="neutral"
              variant="soft"
              :loading="usersLoading"
              @click="emit('search', query)"
            />
          </div>

          <div class="flex flex-wrap items-center gap-2 text-sm">
            <UButton
              :label="$t('admin.notifications.selectShown')"
              color="neutral"
              variant="ghost"
              size="xs"
              :disabled="users.length === 0 || busy"
              @click="emit('selectShown')"
            />
            <UButton
              :label="$t('admin.notifications.clearSelected')"
              color="neutral"
              variant="ghost"
              size="xs"
              :disabled="selected.length === 0 || busy"
              @click="emit('clearSelected')"
            />
            <span class="text-muted">
              {{ $t('admin.notifications.selectedCount', { count: selected.length }) }}
            </span>
          </div>

          <p
            v-if="usersLoading && users.length === 0"
            class="text-muted text-sm"
          >
            {{ $t('common.loading') }}
          </p>
          <p
            v-else-if="users.length === 0"
            class="text-muted text-sm"
          >
            {{ $t('admin.users.empty') }}
          </p>
          <div
            v-else
            class="border-default flex max-h-64 flex-col gap-1 overflow-y-auto rounded-md border p-2"
          >
            <label
              v-for="user in users"
              :key="user.id"
              class="hover:bg-elevated/50 flex cursor-pointer items-center gap-2 rounded px-2 py-1.5 text-sm"
            >
              <input
                type="checkbox"
                :checked="selected.includes(user.id)"
                :disabled="busy"
                @change="emit('toggle', user.id, ($event.target as HTMLInputElement).checked)"
              >
              <span class="truncate">{{ user.email }}</span>
            </label>
          </div>
        </template>
      </div>

      <UFormField :label="$t('admin.notifications.titleLabel')">
        <UInput
          v-model="title"
          class="w-full"
          :placeholder="$t('admin.notifications.titlePlaceholder')"
          maxlength="100"
          :disabled="busy"
        />
      </UFormField>

      <UFormField :label="$t('admin.notifications.bodyLabel')">
        <UTextarea
          v-model="body"
          class="w-full"
          :rows="4"
          :placeholder="$t('admin.notifications.bodyPlaceholder')"
          maxlength="1000"
          :disabled="busy"
        />
      </UFormField>

      <UFormField
        :label="$t('admin.notifications.urlLabel')"
        :help="$t('admin.notifications.urlHelp')"
      >
        <UInput
          v-model="url"
          :maxlength="256"
          class="w-full"
          placeholder="/profile"
          :disabled="busy"
        />
      </UFormField>

      <div class="flex justify-end">
        <UButton
          type="submit"
          :label="$t('admin.notifications.send')"
          icon="i-lucide-send"
          :loading="busy"
          :disabled="busy"
        />
      </div>
    </form>
  </UCard>
</template>
