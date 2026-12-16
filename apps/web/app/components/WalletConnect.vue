<script setup lang="ts">
type PickedWallet = ReturnType<typeof useSolanaWallets>['wallets']['value'][number]

const props = defineProps<{
  /** The page offers its own disconnect action, so hide this one. */
  hideDisconnect?: boolean
  /**
   * Lets the page connect a picked wallet its own way, inside the same tap.
   * It resolves true when it handled the wallet, which then is not connected
   * again here, and false to leave the plain connect to this component.
   */
  connectWith?: (wallet: PickedWallet) => Promise<boolean>
}>()

const emit = defineEmits<{
  /** The person chose a wallet here, not a wallet restored on load. */
  picked: []
}>()

const {
  wallets, selectedWallet, selectWallet
} = useSolanaWallets()
const {
  publicKey,
  connected,
  connecting,
  connect,
  canConnect,
  retryAutoConnect
} = useSolanaWallet()

/** Disconnecting the linked wallet also removes it from the account. */
const { disconnecting, failure, blocked, disconnectNow } = useWalletDisconnect()

/** A wallet answered in this tab with no request left to finish it. */
const { lost: returnLost, forget: forgetReturnLost } = useWalletReturnNotice()

/**
 * The wallets that open Payvand in their own browser. On iOS these are the
 * reliable way to connect: the page runs where the wallet can inject itself,
 * so nothing has to travel back through another browser tab.
 */
const deepLinkWallets = computed(
  () => wallets.value.filter(wallet => wallet.source === 'deep-link')
)

/** Where to reopen this page in that wallet, or null when it has no such link. */
function browserLink(wallet: { name?: string }) {
  if (typeof window === 'undefined') return null
  return walletBrowserLink(wallet, window.location.href, window.location.origin)
}

watch(connected, (isConnected) => {
  if (isConnected) forgetReturnLost()
})

/**
 * vue-solana runs its autoConnect once while the app boots. An extension that
 * is not answering at that instant — still injecting, locked, or racing wallet
 * discovery — burns that one attempt, so a reload falls back to the connect
 * buttons even though the wallet would reconnect without a popup.
 *
 * `retryAutoConnect()` is the library's own retry: it waits for an attempt in
 * flight, shares concurrent calls, resolves `false` instead of rejecting, and
 * stops after `USER_REJECTED` or after a silent restore with no prior
 * authorization. The timers and the wallet-list watch stay because they are
 * when an extension usually becomes visible.
 */
const RETRY_DELAYS_MS = [600, 3000]

/**
 * Disconnecting is a choice the retries must respect: the library still holds
 * the selected wallet, so a retry would connect the wallet the user just left.
 * Picking a wallet again clears this.
 *
 * The flag is in memory only: `disconnect()` persists the selection with
 * `connected: false`, which `autoConnect` would restore on the next load, so
 * `handleDisconnect` clears the selection instead of storing a second flag.
 */
let userDisconnected = false

/**
 * iOS opens the wallet's answer in another tab, so the connect that started
 * here can stay pending for ten minutes. On the way back to this tab the
 * spinner is wrong, so the buttons come back without it.
 */
const interrupted = ref(false)

/** The wallet `connectWith` is busy with, for its button's spinner. */
const handing = ref<string | null>(null)

let retryTimers: ReturnType<typeof setTimeout>[] = []

function retry() {
  if (userDisconnected || connected.value || connecting.value) return
  void retryAutoConnect()
}

function stopWaitingWhenBack() {
  if (document.visibilityState === 'visible' && connecting.value && !connected.value) {
    interrupted.value = true
  }
}

watch(connecting, (isConnecting) => {
  if (!isConnecting) interrupted.value = false
})

onMounted(() => {
  retryTimers = RETRY_DELAYS_MS.map(delay => setTimeout(retry, delay))
  document.addEventListener('visibilitychange', stopWaitingWhenBack)
})

// Extensions inject their wallet-standard interface at different times, so
// also retry whenever the list grows.
watch(wallets, retry)

onUnmounted(() => {
  for (const timer of retryTimers) clearTimeout(timer)
  document.removeEventListener('visibilitychange', stopWaitingWhenBack)
})

async function handleDisconnect() {
  userDisconnected = true
  await disconnectNow()
}

async function pick(wallet: PickedWallet) {
  // A wallet is already open for `connectWith`; a second request would race it.
  if (handing.value) return
  userDisconnected = false
  interrupted.value = false
  forgetReturnLost()
  emit('picked')
  selectWallet(wallet)
  await nextTick()
  if (props.connectWith && !connected.value) {
    handing.value = wallet.name
    try {
      if (await props.connectWith(wallet)) return
    } finally {
      handing.value = null
    }
  }
  if (canConnect.value && !connected.value) await connect()
}

function shorten(value: string) {
  return `${value.slice(0, 4)}…${value.slice(-4)}`
}
</script>

<template>
  <div class="flex flex-col gap-2">
    <!-- A wallet that answered here with no request to finish it: the connect
         cannot complete in this tab, so say so rather than show nothing. -->
    <UAlert
      v-if="returnLost && !connected"
      color="warning"
      variant="subtle"
      icon="i-lucide-unplug"
      :title="$t('wallet.returnLostTitle')"
      :description="$t('wallet.returnLost')"
      class="text-start"
    />

    <UAlert
      v-if="failure"
      :color="blocked ? 'warning' : 'error'"
      variant="subtle"
      :icon="blocked ? 'i-lucide-lock' : 'i-lucide-circle-alert'"
      :title="blocked ? $t('profile.unlinkBlockedTitle') : $t('profile.unlinkFailureTitle')"
      class="text-start"
    >
      <template #description>
        {{ failure }}
        <NuxtLink
          v-if="blocked"
          to="/budget"
          class="font-medium text-primary underline-offset-4 hover:underline"
        >
          {{ $t('profile.unlinkBlockedAction') }}
        </NuxtLink>
      </template>
    </UAlert>

    <div class="flex flex-wrap items-center gap-2">
      <template v-if="connected && publicKey">
        <UBadge
          color="primary"
          variant="subtle"
          size="lg"
        >
          {{ shorten(publicKey) }}
        </UBadge>
        <UButton
          v-if="!props.hideDisconnect"
          :label="$t('wallet.disconnect')"
          color="neutral"
          variant="soft"
          size="sm"
          :loading="disconnecting"
          @click="handleDisconnect"
        />
      </template>

      <template v-else>
        <!-- On iPhone the wallet's own browser is the way in: the page there can
             connect and sign, which a browser tab outside it cannot. -->
        <template v-if="deepLinkWallets.length">
          <UAlert
            color="info"
            variant="subtle"
            icon="i-lucide-smartphone"
            :title="$t('wallet.browserTitle')"
            :description="$t('wallet.browserBody')"
            class="w-full text-start"
          />
          <UButton
            v-for="wallet in deepLinkWallets"
            :key="`${wallet.name}-browser`"
            :to="browserLink(wallet) ?? undefined"
            :label="$t('wallet.openInBrowser', { wallet: wallet.name })"
            icon="i-lucide-external-link"
            color="primary"
          />
          <p class="w-full text-sm text-muted">
            {{ $t('wallet.fallbackLead') }}
          </p>
        </template>

        <UButton
          v-for="wallet in wallets"
          :key="wallet.name"
          :label="wallet.name"
          color="primary"
          variant="soft"
          size="sm"
          :loading="(connecting && !interrupted && selectedWallet?.name === wallet.name) || handing === wallet.name"
          @click="pick(wallet)"
        />
        <p
          v-if="!wallets.length"
          class="text-sm text-muted"
        >
          {{ $t('wallet.none') }}
        </p>
      </template>
    </div>
  </div>
</template>
