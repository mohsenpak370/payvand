<script setup lang="ts">
import { NOTICE_MS, useAppNotices } from '~/composables/useAppNotices'

useNoticeWatch()

const { notices, dismiss } = useAppNotices()

function open(notice: { id: string, to: string }) {
  dismiss(notice.id)
  void navigateTo(notice.to)
}
</script>

<template>
  <!-- Above the sticky header, which is at z-50 and comes later in the page. -->
  <div
    class="pointer-events-none fixed top-4 end-4 z-[100] flex w-[min(22rem,calc(100vw-2rem))] flex-col gap-2"
    aria-live="polite"
  >
    <TransitionGroup name="notice">
      <div
        v-for="notice in notices"
        :key="notice.id"
        class="border-default bg-default pointer-events-auto relative overflow-hidden rounded-xl border shadow-lg"
      >
        <button
          type="button"
          class="hover:bg-elevated/50 flex w-full items-start gap-3 p-3 pe-9 text-start"
          @click="open(notice)"
        >
          <img
            v-if="notice.image"
            :src="notice.image"
            alt=""
            class="size-12 shrink-0 object-contain"
          >
          <span
            v-else
            class="bg-primary/10 text-primary flex size-10 shrink-0 items-center justify-center rounded-full"
          >
            <UIcon
              :name="notice.icon || 'i-lucide-bell'"
              class="size-5"
            />
          </span>
          <span class="min-w-0 flex-1">
            <span class="text-primary block text-[11px] font-semibold tracking-wide uppercase">
              {{ notice.kicker }}
            </span>
            <span class="block text-sm font-semibold break-words">{{ notice.title }}</span>
            <span class="text-muted mt-0.5 block text-xs break-words">{{ notice.body }}</span>
          </span>
        </button>
        <UButton
          :aria-label="$t('notices.close')"
          icon="i-lucide-x"
          color="neutral"
          variant="ghost"
          size="xs"
          class="absolute top-1.5 end-1.5"
          @click="dismiss(notice.id)"
        />
        <!-- Runs out as the card closes. -->
        <div
          class="animate-notice-countdown bg-primary absolute inset-x-0 bottom-0 h-1 origin-left rtl:origin-right"
          :style="{ animationDuration: `${NOTICE_MS}ms` }"
          aria-hidden="true"
        />
      </div>
    </TransitionGroup>
  </div>
</template>

<style scoped>
.notice-enter-active,
.notice-leave-active {
  transition: opacity 0.2s ease, transform 0.2s ease;
}
.notice-enter-from,
.notice-leave-to {
  opacity: 0;
  transform: translateY(-0.5rem);
}
</style>
