<script setup lang="ts">
import type { AppNotification } from '~/composables/useNotifications'
import { NOTIFICATION_ICONS, notificationCopy } from '~/composables/useNotifications'

const { t, locale } = useI18n()

useSeoMeta({ title: t('notifications.metaTitle') })
definePageMeta({ middleware: 'auth' })

const { items, unread, loading, failure, refresh, markRead, markAllRead } = useNotifications()
const actionFailure = shallowRef('')

onMounted(refresh)

function when(seconds: number) {
  return new Date(seconds * 1000).toLocaleString(locale.value)
}

function titleOf(item: AppNotification) {
  return notificationCopy(item, t).title
}

function bodyOf(item: AppNotification) {
  return notificationCopy(item, t).body
}

async function onMarkRead(id: string) {
  actionFailure.value = ''
  try {
    await markRead(id)
  } catch (error) {
    actionFailure.value = apiErrorMessage(error, t('notifications.actionFailure'))
  }
}

async function onMarkAll() {
  actionFailure.value = ''
  try {
    await markAllRead()
  } catch (error) {
    actionFailure.value = apiErrorMessage(error, t('notifications.actionFailure'))
  }
}

async function onOpen(id: string) {
  if (!items.value.find(item => item.id === id)?.read_at) {
    await onMarkRead(id)
  }
}
</script>

<template>
  <UPageSection
    :title="$t('notifications.title')"
    :description="$t('notifications.description')"
  >
    <div class="mx-auto flex w-full max-w-3xl min-w-0 flex-col gap-4">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <NuxtLink
          to="/profile"
          class="text-muted hover:text-default flex items-center gap-1.5 text-sm font-medium underline-offset-4 hover:underline"
        >
          <UIcon
            name="i-lucide-arrow-left"
            class="size-4"
          />
          {{ $t('notifications.backToProfile') }}
        </NuxtLink>
        <UButton
          :label="$t('notifications.markAllRead')"
          icon="i-lucide-check-check"
          color="neutral"
          variant="soft"
          size="sm"
          :disabled="loading || unread === 0"
          @click="onMarkAll"
        />
      </div>

      <UAlert
        v-if="failure"
        color="error"
        variant="subtle"
        icon="i-lucide-circle-alert"
        :description="failure"
      >
        <template #actions>
          <UButton
            :label="$t('notifications.retry')"
            color="error"
            variant="subtle"
            size="xs"
            @click="refresh"
          />
        </template>
      </UAlert>
      <UAlert
        v-else-if="actionFailure"
        color="error"
        variant="subtle"
        icon="i-lucide-circle-alert"
        :description="actionFailure"
      />

      <p
        v-if="loading && items.length === 0"
        class="text-muted py-8 text-center text-sm"
      >
        {{ $t('common.loading') }}
      </p>

      <UCard
        v-else-if="items.length === 0"
      >
        <div class="flex flex-col items-center gap-2 py-6 text-center">
          <UIcon
            name="i-lucide-bell-off"
            class="text-muted size-8"
          />
          <p class="text-muted text-sm">
            {{ $t('notifications.empty') }}
          </p>
        </div>
      </UCard>

      <div
        v-else
        class="flex flex-col gap-2"
      >
        <UCard
          v-for="item in items"
          :key="item.id"
          :class="item.read_at ? '' : 'border-primary/40'"
        >
          <div class="flex items-start gap-3">
            <UIcon
              :name="NOTIFICATION_ICONS[item.kind] ?? 'i-lucide-bell'"
              class="mt-0.5 size-5 shrink-0"
              :class="item.read_at ? 'text-muted' : 'text-primary'"
            />
            <div class="min-w-0 flex-1">
              <div class="flex flex-wrap items-center gap-2">
                <component
                  :is="item.url ? 'NuxtLink' : 'span'"
                  :to="item.url || undefined"
                  class="font-medium"
                  :class="item.url ? 'hover:text-primary underline-offset-4 hover:underline' : ''"
                  @click="item.url ? onOpen(item.id) : undefined"
                >
                  {{ titleOf(item) }}
                </component>
                <UBadge
                  v-if="!item.read_at"
                  color="primary"
                  variant="subtle"
                  size="sm"
                >
                  {{ $t('notifications.unread') }}
                </UBadge>
              </div>
              <p class="text-muted mt-1 text-sm break-words">
                {{ bodyOf(item) }}
              </p>
              <p class="text-muted mt-2 text-xs">
                {{ when(item.created_at) }}
              </p>
            </div>
            <UButton
              v-if="!item.read_at"
              :label="$t('notifications.markRead')"
              color="neutral"
              variant="ghost"
              size="xs"
              @click="onMarkRead(item.id)"
            />
          </div>
        </UCard>
      </div>
    </div>
  </UPageSection>
</template>
