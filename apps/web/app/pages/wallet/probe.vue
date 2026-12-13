<script setup lang="ts">
/**
 * Plan 0022, Phase 1 probe — throwaway.
 *
 * Starts a real wallet connect, then reads the answer the return page posted.
 * On an iPhone: open this page in the installed app, tap a wallet, approve, and
 * the answer opens in Safari. Come back here and the address appears.
 */
import type { ProbeWallet } from '~/utils/walletProbe'

useSeoMeta({ title: 'Wallet connect probe' })

const config = useRuntimeConfig()
const states = ref<'idle' | 'waiting' | 'done' | 'failed'>('idle')
const address = ref('')
const detail = ref('')
const bytes = ref(0)
const pending = ref(false)

const cluster = String(config.public.cluster ?? 'devnet')

function open(wallet: ProbeWallet) {
  if (typeof window === 'undefined') return
  address.value = ''
  detail.value = ''
  bytes.value = 0
  const url = startProbe(wallet, window.location.origin, `${window.location.origin}/wallet/return`, cluster)
  states.value = 'waiting'
  window.location.assign(url)
}

/** Reads the posted answer once, and opens it with this app's key. */
async function poll() {
  if (typeof window === 'undefined' || states.value === 'done') return
  if (!pendingProbe()) {
    pending.value = false
    if (states.value === 'waiting') {
      states.value = 'failed'
      detail.value = 'This app has no pending request. Start again.'
    }
    return
  }
  pending.value = true
  try {
    const { answer } = await $fetch<{ answer: string | null }>('/api/wallet/probe')
    if (!answer) return
    bytes.value = answer.length
    const read = readProbeAnswer(answer, pendingProbe()!)
    address.value = read.address
    states.value = 'done'
    clearProbe()
    pending.value = false
  } catch (error) {
    states.value = 'failed'
    detail.value = error instanceof Error ? error.message : String(error)
  }
}

function onVisible() {
  if (document.visibilityState === 'visible') void poll()
}

let timer: ReturnType<typeof setInterval> | undefined

onMounted(() => {
  pending.value = Boolean(pendingProbe())
  // The app is suspended while the wallet is open, so the timer only runs while
  // this page is in front; the visibility event catches the return.
  timer = setInterval(() => {
    if (states.value === 'waiting' && document.visibilityState === 'visible') void poll()
  }, 3_000)
  document.addEventListener('visibilitychange', onVisible)
  void poll()
})

onUnmounted(() => {
  clearInterval(timer)
  document.removeEventListener('visibilitychange', onVisible)
})

function reset() {
  clearProbe()
  pending.value = false
  states.value = 'idle'
  address.value = ''
  detail.value = ''
  bytes.value = 0
}
</script>

<template>
  <UPageSection
    title="Wallet connect probe"
    description="Phase 1 of plan 0022: does a wallet's answer, posted in the browser it opens, reach this app?"
  >
    <div class="mx-auto flex w-full max-w-xl flex-col gap-4">
      <div class="flex flex-wrap gap-2">
        <UButton
          v-for="wallet in PROBE_WALLETS"
          :key="wallet.id"
          :label="wallet.name"
          color="primary"
          variant="soft"
          @click="open(wallet)"
        />
        <UButton
          v-if="pending || states !== 'idle'"
          label="Reset"
          color="neutral"
          variant="ghost"
          @click="reset"
        />
      </div>

      <p class="text-sm text-muted">
        Cluster: {{ cluster }}. The answer opens at <code>/wallet/return</code>, which posts it here.
      </p>

      <UAlert
        v-if="states === 'waiting'"
        color="info"
        variant="subtle"
        icon="i-lucide-smartphone"
        title="Waiting for the wallet"
        description="Approve the connect in the wallet. Its answer opens in Safari; then come back to this page."
      />

      <UAlert
        v-else-if="states === 'done'"
        color="success"
        variant="subtle"
        icon="i-lucide-check"
        title="The answer reached this app"
        :description="`Address ${shortenAddress(address)} — ${bytes} bytes of answer, opened with this app's key.`"
      />

      <UAlert
        v-else-if="states === 'failed'"
        color="error"
        variant="subtle"
        icon="i-lucide-circle-alert"
        title="The answer did not reach this app"
        :description="detail"
      />

      <p
        v-if="states === 'done'"
        class="font-mono text-sm break-all text-muted"
      >
        {{ address }}
      </p>
    </div>
  </UPageSection>
</template>
