<script setup lang="ts">
import { shallowRef } from 'vue'
import { linkWalletFor, useLinkWallet, relayedWalletSigningOn } from '~/composables/useLinkWallet'

type PickedWallet = ReturnType<typeof useSolanaWallets>['wallets']['value'][number]

const props = defineProps<{
  /** The page offers its own disconnect action, so hide this one. */
  hideDisconnect?: boolean
  /**
   * The page runs the linking flow itself (the profile card and the link-ticket
   * page do), so this component neither links a wallet nor prepares a sign-in.
   */
  hideLink?: boolean
  /**
   * Lets the page connect a picked wallet its own way, inside the same tap.
   * It resolves true when it handled the wallet, which then is not connected
   * again here, and false to leave the plain connect to this component.
   */
  connectWith?: (wallet: PickedWallet) => Promise<boolean>
  /**
   * In the installed iPhone app, how the page hands a picked wallet to the
   * wallet's own browser (the profile sends a link ticket). Without it, the
   * current page reopens there.
   */
  handOff?: (wallet: PickedWallet) => Promise<void>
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

/**
 * Connecting a wallet on a signed-in page also links it to the account, the
 * same way the profile page does. That flow runs here only when the page did
 * not bring its own: profile passes `connectWith` and `hideLink`, and the
 * link-ticket page passes `hideLink`, so neither starts a second one.
 */
const { user } = useAuth()
const linkedWallet = computed(() => user.value?.wallet ?? null)
const ownsLink = !props.hideLink && !props.connectWith
const linkFlow = ownsLink
  ? useWalletLinking({ linkedWallet, enabled: computed(() => Boolean(user.value)) })
  : null
const canSignIn = linkFlow?.canSignIn ?? ref(false)
const signing = linkFlow?.signing ?? ref(false)
const linking = linkFlow?.linking ?? ref(false)
const linkFailure = linkFlow?.linkFailure ?? ref('')
const switchNeeded = linkFlow?.switchNeeded ?? ref(false)
const linkWalletNow = linkFlow?.linkWalletNow ?? (async () => {})
const noteWalletPick = linkFlow?.noteWalletPick ?? (() => {})
const connectAndLink = linkFlow?.connectAndLink ?? (async () => false)

/**
 * Behind `NUXT_PUBLIC_RELAYED_WALLET_SIGNING` (plan 0022): a deep-link wallet connects
 * through the link client, whose answer reaches this page even in the installed
 * iPhone app. The wallet is not asked to sign right after: opening it again
 * needs a fresh tap, so the page's own link button asks for the signature.
 */
const linkRoad = relayedWalletSigningOn() ? useLinkWallet() : null
const linkConnectFailed = ref(false)
/** The wallet whose relayed connect failed, which the handoff can still reach. */
const linkFailedWallet = shallowRef<PickedWallet | null>(null)

/** A wallet answered in this tab with no request left to finish it. */
const { lost: returnLost, forget: forgetReturnLost } = useWalletReturnNotice()

/**
 * The wallets that live in this browser: an extension, or the wallet whose own
 * browser this page is running in. When there is one, it is the only way in.
 */
const browserWallets = computed(
  () => wallets.value.filter(wallet => wallet.source !== 'deep-link')
)

/**
 * The wallets to connect here. On an iPhone browser with no wallet inside it,
 * vue-solana lists a fixed set of wallet apps that connect by deep link: a web
 * page cannot tell which apps are installed.
 */
const connectWallets = computed(
  () => browserWallets.value.length ? browserWallets.value : wallets.value
)

/**
 * The wallet picked last time on this device goes first. In the iPhone list,
 * which is not what is installed, the others fold behind "Other wallets" so the
 * one this person has is the only obvious choice. Read on mount: the server
 * render has no storage, and the first client render must match it.
 */
const lastWallet = ref<string | null>(null)
const showOthers = ref(false)
const fixedList = computed(() => !browserWallets.value.length)

/**
 * The installed iPhone app. A wallet's answer would open in Safari, which does
 * not share this app's storage, so a connect started here never finishes. A
 * pick hands the step to the wallet's own browser instead, one way, and the app
 * reads the result when the person comes back. Read on mount, like the list.
 */
const homeScreenApp = ref(false)
const orderedWallets = computed(() => rememberedFirst(connectWallets.value, lastWallet.value))
const remembered = computed(() => {
  const first = orderedWallets.value[0]
  return first && first.name === lastWallet.value ? first : null
})
const foldOthers = computed(
  () => fixedList.value && !!remembered.value && orderedWallets.value.length > 1 && !showOthers.value
)
const shownWallets = computed(
  () => foldOthers.value ? orderedWallets.value.slice(0, 1) : orderedWallets.value
)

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
  lastWallet.value = readLastWallet()
  homeScreenApp.value = detectIosHomeScreenApp()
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

/** Sends the picked wallet's step to its own browser; this app stays put. */
async function handOffToWallet(wallet: PickedWallet) {
  handing.value = wallet.name
  try {
    if (props.handOff) {
      await props.handOff(wallet)
      return
    }
    const link = walletBrowserLink(wallet, window.location.href, window.location.origin)
    if (link) window.location.assign(link)
  } finally {
    handing.value = null
  }
}

async function connectByLink(wallet: PickedWallet) {
  userDisconnected = false
  interrupted.value = false
  linkConnectFailed.value = false
  forgetReturnLost()
  writeLastWallet(wallet.name)
  handing.value = wallet.name
  try {
    await linkRoad!.connect(wallet)
  } catch (cause) {
    if ((cause as { code?: string }).code !== 'USER_REJECTED') {
      linkConnectFailed.value = true
      linkFailedWallet.value = wallet
    }
  } finally {
    handing.value = null
  }
}

async function pick(wallet: PickedWallet) {
  // A wallet is already open for `connectWith`; a second request would race it.
  if (handing.value) return
  if (linkRoad && linkWalletFor(wallet)) {
    await connectByLink(wallet)
    return
  }
  if (homeScreenApp.value && wallet.source === 'deep-link') {
    writeLastWallet(wallet.name)
    await handOffToWallet(wallet)
    return
  }
  userDisconnected = false
  interrupted.value = false
  forgetReturnLost()
  emit('picked')
  // Stored for the next visit only: reordering the list under the finger that
  // just picked would move the buttons mid-tap.
  writeLastWallet(wallet.name)
  selectWallet(wallet)
  await nextTick()
  // The shared link flow needs the same pick signal the profile card emits.
  if (ownsLink) noteWalletPick()
  const connectWith = props.connectWith ?? connectAndLink
  if (!connected.value) {
    handing.value = wallet.name
    try {
      if (await connectWith(wallet)) return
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

    <UAlert
      v-if="linkConnectFailed && !connected"
      color="error"
      variant="subtle"
      icon="i-lucide-circle-alert"
      :title="$t('wallet.linkConnectFailed')"
      class="text-start"
    >
      <!-- Plan 0030's one-way handoff, the way out when the relay fails. -->
      <template
        v-if="homeScreenApp && linkFailedWallet"
        #description
      >
        <UButton
          :label="$t('wallet.finishInWalletInstead', { wallet: linkFailedWallet.name })"
          icon="i-lucide-external-link"
          color="neutral"
          variant="outline"
          size="sm"
          class="mt-1"
          @click="handOffToWallet(linkFailedWallet)"
        />
      </template>
    </UAlert>

    <UAlert
      v-if="ownsLink && linkFailure"
      color="error"
      variant="subtle"
      icon="i-lucide-circle-alert"
      :title="$t('profile.linkFailureTitle')"
      :description="linkFailure"
      class="text-start"
    />

    <UAlert
      v-if="ownsLink && switchNeeded && publicKey"
      color="warning"
      variant="subtle"
      icon="i-lucide-repeat"
      :title="$t('profile.differentWalletTitle')"
      :description="$t('profile.differentWalletDescription', {
        linked: shorten(linkedWallet ?? ''),
        connected: shorten(publicKey)
      })"
      class="text-start"
    />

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
        <!-- A connected wallet on a signed-in page links itself after a pick;
             these cover the cases the pick cannot: a wallet restored on load,
             or one that differs from the linked wallet. -->
        <UButton
          v-if="ownsLink && !linkedWallet && canSignIn"
          :label="$t('profile.linkThisWallet')"
          icon="i-lucide-link"
          color="neutral"
          variant="soft"
          size="sm"
          :loading="linking || signing"
          @click="linkWalletNow"
        />
        <UButton
          v-if="ownsLink && switchNeeded && canSignIn"
          :label="$t('profile.switchWallet')"
          icon="i-lucide-repeat"
          size="sm"
          :loading="linking || signing"
          @click="linkWalletNow"
        />
      </template>

      <template v-else>
        <!-- An iPhone browser lists wallet apps rather than wallets it found, so
             the buttons get a heading saying what they do. -->
        <p
          v-if="fixedList && connectWallets.length"
          class="w-full text-start text-sm font-medium"
        >
          {{ $t('wallet.connectTitle') }}
        </p>
        <p
          v-if="fixedList && homeScreenApp && connectWallets.length"
          class="w-full text-start text-sm text-muted"
        >
          {{ $t('wallet.finishInWallet') }}
        </p>
        <UButton
          v-for="wallet in shownWallets"
          :key="wallet.name"
          :label="wallet.name"
          color="primary"
          variant="soft"
          size="sm"
          :loading="(connecting && !interrupted && selectedWallet?.name === wallet.name) || handing === wallet.name || (linking && selectedWallet?.name === wallet.name)"
          @click="pick(wallet)"
        />
        <UButton
          v-if="foldOthers"
          :label="$t('wallet.otherWallets')"
          color="neutral"
          variant="link"
          size="sm"
          @click="showOthers = true"
        />
        <p
          v-if="!connectWallets.length"
          class="text-sm text-muted"
        >
          {{ $t('wallet.none') }}
        </p>
      </template>
    </div>
  </div>
</template>
