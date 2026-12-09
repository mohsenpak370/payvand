<script setup lang="ts">
const { wallets, selectedWallet, selectWallet } = useSolanaWallets()
const {
  publicKey,
  connected,
  connecting,
  connect,
  disconnect,
  canConnect,
  retryAutoConnect
} = useSolanaWallet()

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

let retryTimers: ReturnType<typeof setTimeout>[] = []

function retry() {
  if (userDisconnected || connected.value || connecting.value) return
  void retryAutoConnect()
}

onMounted(() => {
  retryTimers = RETRY_DELAYS_MS.map(delay => setTimeout(retry, delay))
})

// Extensions inject their wallet-standard interface at different times, so
// also retry whenever the list grows.
watch(wallets, retry)

onUnmounted(() => {
  for (const timer of retryTimers) clearTimeout(timer)
})

async function handleDisconnect() {
  userDisconnected = true
  await disconnect()
  // Drop the persisted selection so a reload cannot restore it.
  selectWallet(null)
}

async function pick(wallet: NonNullable<typeof selectedWallet.value>) {
  userDisconnected = false
  selectWallet(wallet)
  await nextTick()
  if (canConnect.value && !connected.value) await connect()
}

function shorten(value: string) {
  return `${value.slice(0, 4)}…${value.slice(-4)}`
}
</script>

<template>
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
        :label="$t('wallet.disconnect')"
        color="neutral"
        variant="soft"
        size="sm"
        @click="handleDisconnect"
      />
    </template>

    <template v-else>
      <UButton
        v-for="wallet in wallets"
        :key="wallet.name"
        :label="wallet.name"
        color="primary"
        variant="soft"
        size="sm"
        :loading="connecting && selectedWallet?.name === wallet.name"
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
</template>
