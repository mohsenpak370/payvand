<script setup lang="ts">
const notifications = usePushNotifications()

const choice = computed({
  get: () => notifications.subscribed.value,
  set: (next: boolean) => {
    void (next ? notifications.enable() : notifications.disable())
  }
})
</script>

<template>
  <UCard
    v-if="notifications.supported.value || notifications.needsInstall.value"
    class="min-w-0"
  >
    <div class="flex flex-col gap-3">
      <div>
        <h2 class="text-base font-semibold">
          {{ $t('shops.notificationsTitle') }}
        </h2>
        <p class="text-sm text-muted">
          {{ $t('shops.notificationsDescription') }}
        </p>
      </div>

      <UAlert
        v-if="notifications.needsInstall.value"
        color="neutral"
        variant="subtle"
        icon="i-lucide-square-plus"
        :title="$t('settings.notificationsInstallTitle')"
        :description="$t('settings.notificationsInstallSteps')"
      />

      <UFormField :label="$t('shops.notificationsLabel')">
        <USwitch
          v-model="choice"
          :label="$t('shops.notificationsSwitch')"
          :disabled="!notifications.available.value || notifications.busy.value"
        />
      </UFormField>

      <UAlert
        v-if="notifications.failure.value"
        color="error"
        variant="subtle"
        icon="i-lucide-circle-alert"
        :description="notifications.failure.value"
      />
    </div>
  </UCard>
</template>
