<script setup lang="ts">
import LanguageSwitch from '~/components/LanguageSwitch.vue'
import type { AppNotification } from '~/composables/useNotifications'
import { notificationCopy, useNotifications } from '~/composables/useNotifications'

const { t } = useI18n()
const { cluster } = useRuntimeConfig().public
const { user } = useAuth()
const { signOut } = useSignOut()
const { isAdmin } = useAdminAccess()
const { unread, items: notifications, refresh: refreshNotifications, markAllRead } = useNotifications()
/** The bell's counter; empty when everything is read. The marks around 99+ keep
 *  its plus sign on the right in Persian. */
const unreadLabel = computed(() => unread.value > 99 ? '\u206699+\u2069' : unread.value > 0 ? String(unread.value) : '')

const notificationsOpen = ref(false)
/** The dropdown is for news only; the page keeps everything. */
const newNotifications = computed(() => notifications.value.filter(item => !item.read_at).slice(0, 4))
const markingAll = ref(false)
const markAllFailure = ref('')
watch(notificationsOpen, (open) => {
  markAllFailure.value = ''
  if (open) void refreshNotifications()
})

async function onMarkAllRead() {
  if (markingAll.value) return
  markingAll.value = true
  markAllFailure.value = ''
  try {
    await markAllRead()
  } catch (error) {
    markAllFailure.value = apiErrorMessage(error, t('notifications.actionFailure'))
  } finally {
    markingAll.value = false
  }
}

function openNotifications() {
  notificationsOpen.value = false
  void navigateTo('/notifications')
}

function notificationTitle(item: AppNotification) {
  return notificationCopy(item, t).title
}

function notificationBody(item: AppNotification) {
  return notificationCopy(item, t).body
}

// The pages this layout wraps are prerendered in the default language, so a
// Persian reader loads English markup. Vue repairs the text while hydrating but
// leaves attributes alone, which is why the logo's "Payvand home" and the menu
// button's "Open menu" stayed English. Re-creating the chrome once the client
// knows which language the reader picked renders those attributes in it too.
const hydrated = ref(false)
onMounted(() => {
  hydrated.value = true
})

// The session lives in localStorage, so the server always renders the signed-out
// header. The session plugin restores it on `app:mounted`, which can land while
// the page below is still hydrating: the account menu then appeared mid-hydration,
// shifted every generated id after it and filled the console with mismatch
// warnings. The signed-in header waits for the remount above instead.
const account = computed(() => (hydrated.value ? user.value : null))

// Shops are a seller's own catalogue: shown to a signed-in account that has
// not switched them off in settings.
const { shopsEnabled } = useShopPreference()
const showShops = computed(() => !!account.value && shopsEnabled.value)

async function onSignOut() {
  await signOut()
  await navigateTo('/')
}

const accountMenu = computed(() => [
  [
    { label: t('app.account.profile'), icon: 'i-lucide-circle-user-round', to: '/profile' },
    ...(showShops.value
      ? [{ label: t('app.account.shops'), icon: 'i-lucide-store', to: '/shops' }]
      : []),
    { label: t('app.account.settings'), icon: 'i-lucide-settings', to: '/profile?tab=settings' },
    ...(isAdmin.value
      ? [{ label: t('app.account.admin'), icon: 'i-lucide-shield-check', to: '/admin' }]
      : [])
  ],
  [
    { label: t('app.account.signOut'), icon: 'i-lucide-log-out', onSelect: onSignOut }
  ]
])
</script>

<template>
  <div>
    <ClientOnly>
      <AppNoticeStack />
    </ClientOnly>
    <UHeader :key="hydrated ? 'client' : 'prerendered'">
      <template #left>
        <NuxtLink
          to="/"
          :aria-label="$t('app.brandHome')"
          class="focus-visible:outline-3 outline-primary/25 flex items-center gap-2 rounded-md p-1 -ms-1"
        >
          <img
            src="/logo.png"
            alt=""
            width="356"
            height="368"
            class="h-10.5 w-auto shrink-0"
          >
          <span class="relative text-2xl font-bold">
            <span class="text-primary">{{ $t('app.brandWord.lead') }}</span>{{ $t('app.brandWord.rest') }}
            <UBadge
              color="success"
              variant="subtle"
              size="sm"
              class="absolute -top-2 inset-s-full ms-1"
            >
              {{ cluster }}
            </UBadge>
          </span>
        </NuxtLink>
      </template>

      <template #default>
        <nav
          :aria-label="$t('app.nav.primary')"
          class="flex items-center gap-6"
        >
          <NuxtLink
            to="/start"
            class="text-muted hover:text-primary text-sm font-medium underline-offset-4 hover:underline"
          >
            {{ $t('app.nav.start') }}
          </NuxtLink>
          <NuxtLink
            to="/payment"
            class="text-muted hover:text-primary text-sm font-medium underline-offset-4 hover:underline"
          >
            {{ $t('app.nav.createPayment') }}
          </NuxtLink>
          <NuxtLink
            to="/scan"
            class="text-muted hover:text-primary text-sm font-medium underline-offset-4 hover:underline"
          >
            {{ $t('app.nav.scanAndPay') }}
          </NuxtLink>
          <NuxtLink
            to="/learn"
            class="text-muted hover:text-primary text-sm font-medium underline-offset-4 hover:underline"
          >
            {{ $t('app.nav.learn') }}
          </NuxtLink>
        </nav>
      </template>

      <template #right>
        <LanguageSwitch
          class="hidden lg:inline-flex"
          size="sm"
        />
        <nav
          :aria-label="$t('app.nav.account')"
          class="hidden items-center gap-1 lg:flex"
        >
          <template v-if="account">
            <UPopover
              v-model:open="notificationsOpen"
              :ui="{ content: 'p-0 w-80 max-w-[calc(100vw-2rem)]' }"
            >
              <!-- The click goes through the chip to the bell under it. -->
              <UChip
                :text="unreadLabel"
                :show="!!unreadLabel"
                size="3xl"
                :ui="{ base: 'top-1 right-1 pointer-events-none h-4 min-w-4 px-1 text-[10px] tabular-nums' }"
              >
                <UButton
                  color="neutral"
                  variant="ghost"
                  icon="i-lucide-bell"
                  :aria-label="unreadLabel ? `${$t('app.account.notifications')} (${unreadLabel})` : $t('app.account.notifications')"
                />
              </UChip>
              <template #content>
                <div class="w-full">
                  <div class="border-default flex items-center justify-between border-b px-3 py-2">
                    <span class="text-sm font-semibold">
                      {{ $t('app.account.notifications') }}
                    </span>
                    <div
                      v-if="unreadLabel"
                      class="flex items-center gap-1"
                    >
                      <UBadge
                        :label="unreadLabel"
                        color="primary"
                        variant="subtle"
                        size="sm"
                        class="tabular-nums"
                      />
                      <!-- Opening the dropdown focuses this button; only a
                           keyboard's focus should raise the tooltip with it. -->
                      <UTooltip
                        :text="$t('notifications.markAllRead')"
                        ignore-non-keyboard-focus
                      >
                        <UButton
                          icon="i-lucide-check-check"
                          color="neutral"
                          variant="ghost"
                          size="xs"
                          square
                          :loading="markingAll"
                          :aria-label="$t('notifications.markAllRead')"
                          @click="onMarkAllRead"
                        />
                      </UTooltip>
                    </div>
                  </div>
                  <p
                    v-if="markAllFailure"
                    role="alert"
                    class="text-error px-3 pt-2 text-xs"
                  >
                    {{ markAllFailure }}
                  </p>
                  <p
                    v-if="newNotifications.length === 0"
                    class="text-muted px-3 py-5 text-center text-sm"
                  >
                    {{ $t('notifications.noNew') }}
                  </p>
                  <ul
                    v-else
                    class="divide-default divide-y"
                  >
                    <li
                      v-for="item in newNotifications"
                      :key="item.id"
                    >
                      <button
                        type="button"
                        class="hover:bg-elevated/60 block w-full px-3 py-2.5 text-start"
                        @click="openNotifications"
                      >
                        <span class="block truncate text-sm font-medium">
                          {{ notificationTitle(item) }}
                        </span>
                        <span class="text-muted line-clamp-2 block text-xs">
                          {{ notificationBody(item) }}
                        </span>
                      </button>
                    </li>
                  </ul>
                  <div class="border-default border-t p-1">
                    <UButton
                      to="/notifications"
                      :label="$t('notifications.seeAll')"
                      color="neutral"
                      variant="ghost"
                      size="sm"
                      block
                      @click="notificationsOpen = false"
                    />
                  </div>
                </div>
              </template>
            </UPopover>
            <UDropdownMenu
              :items="accountMenu"
              :ui="{
                content: 'w-44'
              }"
            >
              <UButton
                color="neutral"
                variant="ghost"
                icon="i-lucide-circle-user-round"
                trailing-icon="i-lucide-chevrons-up-down"
                :label="account.username || account.email"
                class="max-w-44"
              />
            </UDropdownMenu>
          </template>
          <template v-else>
            <UButton
              to="/signin"
              :label="$t('app.auth.signIn')"
              color="neutral"
              variant="ghost"
            />
            <UButton
              to="/signup"
              :label="$t('app.auth.signUp')"
              color="primary"
              variant="soft"
              icon="i-lucide-user-plus"
            />
          </template>
        </nav>

        <UColorModeButton />
      </template>

      <!-- Mobile burger menu: every link that leaves the desktop header. -->
      <template #body>
        <nav
          :aria-label="$t('app.nav.menu')"
          class="flex flex-col gap-1"
        >
          <UButton
            to="/start"
            :label="$t('app.nav.start')"
            color="neutral"
            variant="soft"
            icon="i-lucide-rocket"
            block
            class="justify-start"
          />
          <UButton
            to="/payment"
            :label="$t('app.nav.createPayment')"
            color="neutral"
            variant="soft"
            icon="i-lucide-qr-code"
            block
            class="justify-start"
          />
          <UButton
            to="/scan"
            :label="$t('app.nav.scanAndPay')"
            color="neutral"
            variant="soft"
            icon="i-lucide-scan-line"
            block
            class="justify-start"
          />
          <UButton
            to="/learn"
            :label="$t('app.nav.learnAboutCrypto')"
            color="neutral"
            variant="soft"
            icon="i-lucide-graduation-cap"
            block
            class="justify-start"
          />

          <USeparator class="my-3" />

          <template v-if="account">
            <span
              class="text-muted inline-flex max-w-full items-center gap-1.5 rounded-full bg-elevated/50 px-2.5 py-2 text-xs"
            >
              <UIcon
                name="i-lucide-user-round"
                class="size-3.5 shrink-0"
              />
              <span class="truncate">{{ account.username || account.email }}</span>
            </span>
            <UButton
              to="/profile"
              :label="$t('app.account.profile')"
              color="neutral"
              variant="soft"
              icon="i-lucide-circle-user-round"
              block
              class="justify-start"
            />
            <UButton
              to="/notifications"
              :label="$t('app.account.notifications')"
              color="neutral"
              variant="soft"
              icon="i-lucide-bell"
              block
              class="justify-start"
            >
              <template
                v-if="unreadLabel"
                #trailing
              >
                <UBadge
                  :label="unreadLabel"
                  color="primary"
                  variant="solid"
                  size="sm"
                  class="ms-auto rounded-full tabular-nums"
                />
              </template>
            </UButton>
            <UButton
              v-if="showShops"
              to="/shops"
              :label="$t('app.account.shops')"
              color="neutral"
              variant="soft"
              icon="i-lucide-store"
              block
              class="justify-start"
            />
            <UButton
              to="/profile?tab=settings"
              :label="$t('app.account.settings')"
              color="neutral"
              variant="soft"
              icon="i-lucide-settings"
              block
              class="justify-start"
            />
            <UButton
              v-if="isAdmin"
              to="/admin"
              :label="$t('app.account.admin')"
              color="neutral"
              variant="soft"
              icon="i-lucide-shield-check"
              block
              class="justify-start"
            />
            <LanguageSwitch row />
            <UButton
              :label="$t('app.account.signOut')"
              color="neutral"
              variant="soft"
              icon="i-lucide-log-out"
              block
              class="justify-start"
              @click="onSignOut"
            />
          </template>
          <template v-else>
            <UButton
              to="/signin"
              :label="$t('app.auth.signIn')"
              color="neutral"
              variant="soft"
              icon="i-lucide-log-in"
              block
              class="justify-start"
            />
            <UButton
              to="/signup"
              :label="$t('app.auth.signUp')"
              color="primary"
              variant="soft"
              icon="i-lucide-user-plus"
              block
              class="justify-start"
            />
            <LanguageSwitch row />
          </template>
        </nav>
      </template>
    </UHeader>

    <UMain>
      <slot />
    </UMain>

    <USeparator icon="i-lucide-scan-line" />
    <AppFooter :key="hydrated ? 'client' : 'prerendered'" />
  </div>
</template>
