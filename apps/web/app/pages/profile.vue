<script setup lang="ts">
import type { TabsItem } from '@nuxt/ui'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()

useSeoMeta({ title: t('profile.metaTitle') })
definePageMeta({ middleware: 'auth' })

type ProfileTab = 'account' | 'activity' | 'progress' | 'settings'
const PROFILE_TABS: ProfileTab[] = ['account', 'activity', 'settings', 'progress']
const TAB_ICONS: Record<ProfileTab, string> = {
  account: 'i-lucide-circle-user-round',
  activity: 'i-lucide-history',
  progress: 'i-lucide-trophy',
  settings: 'i-lucide-settings'
}

const tabs = computed<TabsItem[]>(() =>
  PROFILE_TABS.map(value => ({ value, label: t(`profile.tabs.${value}`), icon: TAB_ICONS[value] }))
)

/**
 * The open tab lives in `?tab=`, so a reload or the back button lands on the
 * same view. An unknown value falls back to the account tab.
 */
const queryTab = computed(() => {
  const tab = route.query.tab
  return Array.isArray(tab) ? tab[0] : tab
})

const active = computed<ProfileTab>({
  get: () => PROFILE_TABS.find(tab => tab === queryTab.value) ?? 'account',
  set: (tab) => {
    void router.replace({ query: { ...route.query, tab: tab === 'account' ? undefined : tab } })
  }
})

const {
  user,
  linkedWallet,
  showWelcome,
  switchNeeded,
  walletName,
  canOpenInWallet,
  openingInWallet,
  openInWalletNow,
  publicKey,
  connected,
  connecting,
  canSignIn,
  signing,
  linkFailure,
  linking,
  unlinkFailure,
  unlinkBlocked,
  unlinking,
  linkWalletNow,
  noteWalletPick,
  connectAndLink,
  unlinkWalletNow,
  allowanceAddress,
  budgetLoading,
  rows,
  hasBudget,
  needsTopUp,
  topUpCurrencies,
  rolledOver,
  totalRemainingFiat,
  displayCurrency,
  budgetError,
  refreshBudget,
  transactions,
  txLoading,
  txLoadingMore,
  txTotals,
  txTruncated,
  txFailure,
  txMoreFailure,
  txHasMore,
  txPageSize,
  setTxPageSize,
  refreshTransactions,
  loadMoreTransactions,
  progress,
  progressLoading,
  progressError,
  refreshProgress
} = useProfilePage()

const { updateUsername } = useAuth()
const usernameDraft = ref(user.value?.username ?? '')
const usernameBusy = ref(false)
const usernameFailure = ref('')
const usernameSaved = ref(false)

watch(() => user.value?.username, (value) => {
  usernameDraft.value = value ?? ''
})

async function saveUsername() {
  usernameFailure.value = ''
  usernameSaved.value = false
  usernameBusy.value = true
  try {
    await updateUsername(usernameDraft.value.trim())
    usernameSaved.value = true
  } catch (error) {
    usernameFailure.value = apiErrorMessage(error, t('profile.usernameFailure'))
  } finally {
    usernameBusy.value = false
  }
}

/** The rank beside the title, once the account's level is known. */
const rank = computed(() => {
  const key = progress.value?.level.key
  const art = rankArt(key)
  return art ? { art, label: t('profile.progress.rank', { rank: t(`profile.progress.levels.${key}`) }) } : null
})

/** The budget page owns the signature, so the profile's nudge hands over to it. */
function openBudget() {
  return navigateTo('/budget')
}
</script>

<template>
  <UPageSection
    :title="$t('profile.title')"
    :description="$t('profile.signedInAs', { email: user?.email ?? '' })"
    :ui="{ description: 'break-words' }"
  >
    <template #title>
      <span class="inline-flex items-center gap-3">
        {{ $t('profile.title') }}
        <UTooltip
          v-if="rank"
          :text="rank.label"
        >
          <NuxtLink
            :to="{ query: { ...route.query, tab: 'progress' } }"
            :aria-label="rank.label"
            class="shrink-0 rounded-lg"
          >
            <img
              :src="rank.art"
              alt=""
              width="48"
              height="48"
              class="size-10 sm:size-12"
            >
          </NuxtLink>
        </UTooltip>
      </span>
    </template>

    <div class="mx-auto flex w-full max-w-3xl min-w-0 flex-col gap-6">
      <!-- The tab bar scrolls sideways on a phone rather than wrapping. `mb-0`
           undoes the list's -1px margin, which made this box scroll vertically. -->
      <div class="overflow-x-auto">
        <UTabs
          v-model="active"
          :items="tabs"
          :content="false"
          variant="link"
          class="min-w-max"
          :ui="{ list: 'mb-0' }"
        />
      </div>

      <!--
        `v-show`, not `v-if`: switching tabs keeps each card's state and never
        re-reads what was already loaded.
      -->
      <div
        v-show="active === 'account'"
        class="flex min-w-0 flex-col gap-6"
      >
        <ProfileWalletCard
          :linked-wallet="linkedWallet"
          :show-welcome="showWelcome"
          :switch-needed="switchNeeded"
          :wallet-name="walletName"
          :can-open-in-wallet="canOpenInWallet"
          :opening-in-wallet="openingInWallet"
          :connected="connected"
          :public-key="publicKey"
          :can-sign-in="canSignIn"
          :connecting="connecting"
          :signing="signing"
          :linking="linking"
          :link-failure="linkFailure"
          :unlink-failure="unlinkFailure"
          :unlink-blocked="unlinkBlocked"
          :unlinking="unlinking"
          :connect-with="connectAndLink"
          :hand-off="openInWalletNow"
          @link="linkWalletNow"
          @disconnect="unlinkWalletNow"
          @wallet-picked="noteWalletPick"
          @open-in-wallet="openInWalletNow()"
        />

        <ProfileAllowanceCard
          :has-address="!!allowanceAddress"
          :rows="rows"
          :has-budget="hasBudget"
          :total-fiat="totalRemainingFiat"
          :display-currency="displayCurrency"
          :loading="budgetLoading"
          :error="budgetError"
          @retry="refreshBudget"
        />

        <AllowanceTopUpBanner
          v-if="needsTopUp"
          :rolled-over="rolledOver"
          :currencies="topUpCurrencies"
          :action-label="$t('allowance.topUpOnBudget')"
          @top-up="openBudget"
        />

        <UCard class="min-w-0">
          <template #header>
            <div class="flex flex-col gap-1">
              <h2 class="text-base font-semibold">
                {{ $t('profile.usernameTitle') }}
              </h2>
              <p class="text-sm text-muted">
                {{ $t('profile.usernameDescription') }}
              </p>
            </div>
          </template>
          <form
            class="flex flex-col gap-3"
            @submit.prevent="saveUsername"
          >
            <UFormField :label="$t('profile.usernameLabel')">
              <UInput
                v-model="usernameDraft"
                :maxlength="32"
                name="username"
                autocomplete="username"
                class="w-full"
                :placeholder="$t('profile.usernamePlaceholder')"
              />
            </UFormField>
            <UAlert
              v-if="usernameFailure"
              color="error"
              variant="subtle"
              icon="i-lucide-circle-alert"
              :description="usernameFailure"
            />
            <div class="flex items-center gap-3">
              <UButton
                type="submit"
                :label="$t('profile.usernameSave')"
                :loading="usernameBusy"
              />
              <span
                v-if="usernameSaved"
                class="text-sm text-success"
              >
                {{ $t('profile.usernameSaved') }}
              </span>
            </div>
          </form>
        </UCard>
      </div>

      <div
        v-show="active === 'activity'"
        class="flex min-w-0 flex-col gap-6"
      >
        <!-- The three figures first: what the history adds up to, before the rows
             it adds up. -->
        <ProfileFlowCard
          :items="transactions?.items ?? []"
          :totals="txTotals"
          :display-currency="displayCurrency"
          :loading="txLoading"
        />

        <ProfileTransactionsCard
          filter-key="profile"
          :linked-wallet="linkedWallet"
          :transactions="transactions"
          :loading="txLoading"
          :loading-more="txLoadingMore"
          :failure="txFailure"
          :more-failure="txMoreFailure"
          :has-more="txHasMore"
          :truncated="txTruncated"
          :page-size="txPageSize"
          @page-size="setTxPageSize"
          @refresh="() => refreshTransactions(true)"
          @load-more="loadMoreTransactions"
        />
      </div>

      <div
        v-show="active === 'progress'"
        class="flex min-w-0 flex-col gap-6"
      >
        <ProfileProgressCard
          :progress="progress"
          :loading="progressLoading"
          :failure="progressError"
          @retry="refreshProgress"
        />
      </div>

      <div
        v-show="active === 'settings'"
        class="flex min-w-0 flex-col gap-6"
      >
        <ProfileSettingsTab />
      </div>
    </div>
  </UPageSection>
</template>
