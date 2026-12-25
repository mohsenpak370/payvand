<script setup lang="ts">
const { t } = useI18n()

useSeoMeta({ title: t('profile.metaTitle') })
definePageMeta({ middleware: 'auth' })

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
    <div class="mx-auto flex w-full max-w-3xl min-w-0 flex-col gap-6">
      <div class="flex justify-end">
        <UButton
          to="/settings"
          :label="$t('profile.settings')"
          icon="i-lucide-settings"
          color="neutral"
          variant="ghost"
          size="sm"
        />
      </div>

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

      <ProfileProgressCard
        :progress="progress"
        :loading="progressLoading"
        :failure="progressError"
        @retry="refreshProgress"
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
  </UPageSection>
</template>
