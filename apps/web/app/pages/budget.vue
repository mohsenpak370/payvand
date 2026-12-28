<script setup lang="ts">
import { address } from '@vue-solana/nuxt/kit'
import { currencySymbol } from '~/composables/usePaymentApi'
import { relayedWalletSigningOn } from '~/composables/useLinkWallet'

const { t } = useI18n()

useSeoMeta({ title: t('budget.metaTitle') })

definePageMeta({ middleware: 'auth' })

/**
 * Plan 0030: the installed iPhone app holds no wallet connection, and no wallet
 * answer can come back to it. It reads the allowance of the account's linked
 * wallet, and every approval goes to the wallet's own browser one way. The page
 * is client-only, so this is known before the first render.
 */
const homeScreenApp = detectIosHomeScreenApp()
/**
 * Plan 0022, behind `NUXT_PUBLIC_RELAYED_WALLET_SIGNING`: the wallet's answer
 * reaches the installed app through the API, so the page connects and signs in
 * place as it does in a browser. The handoff stays as the way out when a
 * relayed sign fails.
 */
const relayed = homeScreenApp && relayedWalletSigningOn()
/** The installed app without relayed signing: every approval is handed off. */
const handsOff = homeScreenApp && !relayed
const { user } = useAuth()
const linkedWallet = computed(() => (user.value?.wallet ? address(user.value.wallet) : null))
const { wallets } = useSolanaWallets()
const walletApps = computed(() => wallets.value.filter(wallet => wallet.source === 'deep-link'))

const {
  connected,
  currencies,
  activeCurrency,
  limitAmount,
  defaultLimits,
  busy,
  failure,
  failureTitle,
  success,
  view,
  foreignDevice,
  deviceKeyAddress,
  recoverableFloat,
  sweeping,
  refillNeeded,
  budgetsRead,
  openCurrencies,
  saveLimit,
  rotateToThisDevice,
  refill,
  closeBudget,
  closeAll,
  recoverFloat,
  refresh
} = useBudgetPage(handsOff ? { buyer: linkedWallet } : {})

useAllowanceReport(() => openCurrencies.value.length > 0)

const handoff = homeScreenApp
  ? useBudgetHandoff({
      buyer: linkedWallet,
      activeCurrency,
      limitAmount,
      view,
      foreignDevice,
      refresh,
      failure,
      failureTitle,
      success
    })
  : null

type Intent = Parameters<NonNullable<typeof handoff>['handOff']>[0]

/** The approval last tried here, offered to the wallet's browser if it failed. */
const lastIntent = ref<Intent | null>(null)

function signHere(intent: Intent, run: () => Promise<unknown> | unknown) {
  lastIntent.value = intent
  return run()
}

/** Each approval signs here, or goes to the wallet's own browser in the app. */
const onSave = () => (handsOff ? handoff!.handOff('save') : signHere('save', saveLimit))
const onRefill = () => (handsOff ? handoff!.handOff('refill') : signHere('refill', refill))
const onTakeOver = () => (handsOff ? handoff!.handOff('rotate') : signHere('rotate', rotateToThisDevice))

/** A relayed sign failed: the one-way handoff can still finish it. */
const offerHandoff = computed(
  () => relayed && !!handoff && !!linkedWallet.value && !!lastIntent.value && !!failure.value && !busy.value
)

/** Every action waits while a signature — or the quote feeding it — is in flight. */
const working = computed(() => busy.value || Boolean(handoff?.opening.value))

/** `Refill to 0.1 SOL`: the button the nudge offers on this page. */
const refillLabel = computed(() =>
  view.value
    ? t('budget.refill', {
        amount: budgetAmountLabel(activeCurrency.value, view.value.limit)
      })
    : ''
)
</script>

<template>
  <UPageSection
    :title="$t('budget.title')"
  >
    <template #description>
      {{ $t('budget.description') }}
      <NuxtLink
        to="/learn/monthly-allowance-explained"
        class="font-medium text-primary underline-offset-4 hover:underline"
      >
        {{ $t('budget.learnMore') }}
      </NuxtLink>
    </template>

    <UCard>
      <template #header>
        <!-- Title and wallet on two rows: the wallet's note is a sentence, and
             beside the heading it broke the heading on a phone. -->
        <div class="flex flex-col gap-2">
          <h2 class="text-base font-semibold whitespace-nowrap">
            {{ $t('budget.cardTitle') }}
          </h2>
          <WalletConnect v-if="!handsOff" />
        </div>
      </template>

      <div class="flex flex-col gap-4">
        <BudgetCurrencySwitch
          v-if="currencies.length > 1"
          v-model="activeCurrency"
          :currencies="currencies"
        />

        <template v-if="connected && view">
          <AllowanceTopUpBanner
            v-if="view.needsTopUp"
            :rolled-over="view.rolledOver"
            :currencies="currencySymbol(activeCurrency)"
            :action-label="refillLabel"
            @top-up="onRefill"
          />

          <BudgetSummary
            :currency="activeCurrency"
            :limit="view.limit"
            :spendable="view.spendable"
            :pot="view.pot"
            :session-key="view.sessionKey"
            :foreign-device="foreignDevice"
          />

          <p class="text-sm text-muted">
            <span class="font-medium text-highlighted">{{ $t('budget.whereMoney.title') }}</span>
            {{ $t('budget.whereMoney.body') }}
          </p>

          <p class="text-sm text-muted">
            <span class="font-medium text-highlighted">{{ $t('budget.keepSmall.title') }}</span>
            {{ $t('budget.keepSmall.body') }}
            <NuxtLink
              to="/learn/two-wallets"
              class="font-medium text-primary underline-offset-4 hover:underline"
            >
              {{ $t('budget.keepSmall.twoWallets') }}
            </NuxtLink>.
          </p>

          <BudgetForeignDeviceAlert
            v-if="foreignDevice"
            :device-key-address="deviceKeyAddress"
            :busy="working"
            @take-over="onTakeOver"
          />

          <BudgetLimitForm
            v-model="limitAmount"
            :currency="activeCurrency"
            :placeholder="defaultLimits[activeCurrency]"
            help
          />

          <BudgetAllowanceActions
            :currency="activeCurrency"
            :limit="view.limit"
            :refill-needed="refillNeeded"
            :busy="working"
            :open-currencies="openCurrencies"
            :hide-close="handsOff"
            @refill="onRefill"
            @save="onSave"
            @close="closeBudget"
            @close-all="closeAll"
          />

          <p class="text-sm text-muted">
            <span class="font-medium text-highlighted">{{ $t('budget.killSwitch.title') }}</span>
            {{ $t('budget.killSwitch.body') }}
          </p>
        </template>

        <BudgetEnableForm
          v-else-if="connected"
          v-model="limitAmount"
          :currency="activeCurrency"
          :placeholder="defaultLimits[activeCurrency]"
          :busy="working"
          @submit="onSave"
        />

        <p
          v-else-if="handsOff"
          class="text-sm text-muted"
        >
          {{ $t('budget.handoff.linkFirst') }}
          <NuxtLink
            to="/profile"
            class="font-medium text-primary underline-offset-4 hover:underline"
          >
            {{ $t('budget.handoff.linkFirstAction') }}
          </NuxtLink>
        </p>

        <p
          v-else
          class="text-sm text-muted"
        >
          {{ $t('budget.connectPrompt') }}
        </p>

        <!-- The installed app cannot see which wallet apps exist; asked once,
             then remembered with the wallet used to link. -->
        <div
          v-if="handoff?.choosing.value"
          class="flex flex-wrap items-center gap-2"
        >
          <p class="w-full text-sm">
            {{ $t('budget.handoff.whichWallet') }}
          </p>
          <UButton
            v-for="wallet in walletApps"
            :key="wallet.name"
            :label="wallet.name"
            color="primary"
            variant="soft"
            size="sm"
            @click="handoff.handOff(handoff.choosing.value!, wallet.name)"
          />
        </div>

        <UAlert
          v-if="handoff?.pending.value"
          color="info"
          variant="subtle"
          icon="i-lucide-smartphone"
          :title="$t('budget.handoff.waitingTitle')"
        >
          <template #description>
            <p>{{ $t('budget.handoff.waiting') }}</p>
            <p
              v-if="handoff.pendingKey.value"
              class="mt-1"
            >
              {{ $t('budget.handoff.key', { key: allowanceKeyLabel(handoff.pendingKey.value) }) }}
            </p>
          </template>
        </UAlert>

        <BudgetRecoverAlert
          v-if="!handsOff && connected && budgetsRead && recoverableFloat > 0 && !busy"
          :amount="recoverableFloat"
          :busy="working || sweeping"
          @recover="recoverFloat"
        />

        <BudgetStatusAlerts
          :failure="failure"
          :failure-title="failureTitle"
          :success="success"
        />

        <UButton
          v-if="offerHandoff"
          :label="$t('budget.handoff.finishInWalletInstead')"
          icon="i-lucide-external-link"
          color="neutral"
          variant="outline"
          size="sm"
          class="self-start"
          :loading="Boolean(handoff?.opening.value)"
          @click="handoff!.handOff(lastIntent!)"
        />
      </div>
    </UCard>
  </UPageSection>
</template>
