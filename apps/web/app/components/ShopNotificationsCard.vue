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

      <!-- The install steps are written once, in the settings page; this card
           only points there. -->
      <p
        v-if="notifications.needsInstall.value"
        class="text-sm text-muted"
      >
        {{ $t('shops.notificationsNeedsInstall') }}
        <NuxtLink
          to="/settings"
          class="text-primary font-medium"
        >
          {{ $t('shops.notificationsStepsLink') }}
        </NuxtLink>
      </p>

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
