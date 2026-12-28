<script setup lang="ts">
import { useWaitForVisible } from '~/composables/useWaitForVisible'
import { linkWalletFor, useLinkWallet, relayedWalletSigningOn } from '~/composables/useLinkWallet'
import { MAX_EMAIL_LENGTH } from '~/utils/inputLimits'

const { t } = useI18n()

useSeoMeta({ title: t('signin.metaTitle') })

definePageMeta({ layout: 'auth' })

const route = useRoute()
const router = useRouter()
const { signin, ensureSession } = useAuth()
const { signinWithWallet } = useWalletAuth()
const { publicKey, connected, connecting, canConnect, connect } = useSolanaWallet()
const { wallets, selectedWallet, selectWallet } = useSolanaWallets()
/** Behind `NUXT_PUBLIC_RELAYED_WALLET_SIGNING`: deep-link wallets connect by link (plan 0022). */
const linkRoad = relayedWalletSigningOn() ? useLinkWallet() : null
const {
  disconnecting,
  failure: disconnectFailure,
  blocked: disconnectBlocked,
  disconnectNow
} = useWalletDisconnect()
const {
  canSignIn,
  prepare: prepareSignIn,
  connectInput,
  sign,
  prove,
  signingIn: signing
} = useWalletSignIn()
const waitForPageVisible = useWaitForVisible()

const email = ref('')
const password = ref('')
const failure = ref('')
const busy = ref(false)
const walletBusy = ref(false)
const walletFailure = ref('')

/**
 * Wallet discovery only runs in the browser, so before mount there is
 * nothing to report about a missing extension — the note must not flash for
 * wallets that are still injecting.
 */
const walletsReady = ref(false)

const nextPath = computed(() => safeNextPath(route.query.next))

const walletAvailable = computed(() => Boolean(wallets.value.length) || connected.value)

/** Set once the visitor turns out to have no session, so this page stays. */
const staying = ref(false)

onMounted(async () => {
  walletsReady.value = true
  if (await ensureSession()) {
    await router.replace(nextPath.value)
    return
  }
  staying.value = true
})

// Every wallet signs in with fields the API issued. An Android wallet does it
// during the tap, so they are fetched first, and kept fresh while the page is
// open; also when the wallet list fills in after the page has mounted.
watch(
  () => staying.value && wallets.value.length > 0,
  (ready) => {
    if (ready) void prepareSignIn('signin')
  }
)

/**
 * Android's Mobile Wallet Adapter opens the wallet for each request, and only
 * a tap may open it, so a connect followed by a signature cannot both happen.
 * Sign In With Solana does both in one visit. Returns false when the wallet or
 * the API cannot, which leaves the connect-then-sign path below.
 */
async function signInInOneVisit(wallet: (typeof wallets.value)[number]): Promise<boolean> {
  if (!walletSignsInOnConnect(wallet)) return false
  const input = await connectInput('signin')
  if (!input) return false
  const proof = await sign(input)
  await signinWithWallet(proof.address, proof.signature, proof.nonce)
  await router.replace(nextPath.value)
  return true
}

function shorten(value: string) {
  return `${value.slice(0, 4)}…${value.slice(-4)}`
}

async function submit() {
  failure.value = ''
  if (!email.value.trim()) {
    failure.value = t('signin.enterEmail')
    return
  }
  if (!password.value) {
    failure.value = t('signin.enterPassword')
    return
  }

  busy.value = true
  try {
    await signin(email.value, password.value)
    await router.replace(nextPath.value)
  } catch (error) {
    failure.value = apiErrorMessage(error, t('signin.failure'))
  } finally {
    busy.value = false
  }
}

async function handleDisconnect() {
  await disconnectNow()
}

/**
 * Passwordless: one click connects the wallet if needed, then it signs in with
 * fields the API issued (Sign In With Solana). An Android wallet that is not
 * connected yet does both in one visit instead (`signInInOneVisit`). Only
 * wallets already linked from the profile page open a session — otherwise the
 * API says so.
 */
async function submitWallet() {
  // A second tap while the wallet is open would start a second request.
  if (walletBusy.value) return
  walletFailure.value = ''

  walletBusy.value = true
  try {
    if (!connected.value || !publicKey.value) {
      const wallet = selectedWallet.value ?? wallets.value[0]
      if (!wallet) {
        walletFailure.value = t('signin.noWalletFound')
        return
      }
      selectWallet(wallet)
      await nextTick()
      if (linkRoad && linkWalletFor(wallet)) {
        // Opening the wallet again for the signature needs a fresh tap: this
        // button, once more, now that the wallet is connected.
        await linkRoad.connect(wallet)
        return
      } else {
        if (await signInInOneVisit(wallet)) return
        if (canConnect.value) await connect()
      }
      await nextTick()
    }

    if (!publicKey.value) {
      walletFailure.value = t('signin.walletNotConnected')
      return
    }
    if (!canSignIn.value) {
      walletFailure.value = t('signin.cannotSignIn')
      return
    }

    // A mobile wallet answered the connect while its app was still in front.
    if (!(await waitForPageVisible())) return

    const proof = await prove('signin')
    await signinWithWallet(proof.address, proof.signature, proof.nonce)
    await router.replace(nextPath.value)
  } catch (error) {
    const code = (error as { code?: string } | null)?.code
    walletFailure.value
      = code === 'USER_REJECTED'
        ? t('signin.cancelled')
        : apiErrorMessage(error, t('signin.declined'))
  } finally {
    walletBusy.value = false
  }
}
</script>

<template>
  <div>
    <h1 class="text-2xl font-bold tracking-tight sm:text-3xl">
      {{ $t('signin.title') }}
    </h1>
    <p class="mt-2 text-sm leading-relaxed text-muted">
      {{ $t('signin.subtitle') }}
    </p>

    <form
      class="mt-8 flex flex-col gap-4"
      @submit.prevent="submit"
    >
      <UFormField :label="$t('signin.emailLabel')">
        <UInput
          v-model="email"
          :maxlength="MAX_EMAIL_LENGTH"
          type="text"
          name="username"
          autocomplete="username"
          class="w-full"
          :placeholder="$t('signin.emailPlaceholder')"
        />
      </UFormField>

      <PasswordField
        v-model="password"
        :label="$t('signin.passwordLabel')"
        name="password"
        autocomplete="current-password"
        :placeholder="$t('signin.passwordPlaceholder')"
      />

      <p class="-mt-1 text-right text-sm">
        <NuxtLink
          to="/forgot-password"
          class="text-primary font-medium"
        >
          {{ $t('signin.forgot') }}
        </NuxtLink>
      </p>

      <UAlert
        v-if="failure"
        color="error"
        variant="subtle"
        icon="i-lucide-circle-alert"
        :description="failure"
      />

      <UButton
        type="submit"
        :label="$t('signin.submit')"
        icon="i-lucide-arrow-right"
        size="lg"
        :loading="busy"
        block
      />
    </form>

    <USeparator
      :label="$t('signin.or')"
      class="my-6"
    />

    <div class="flex flex-col gap-3">
      <div
        v-if="connected && publicKey"
        class="flex items-center justify-between gap-3 rounded-lg border border-default bg-elevated/50 px-3 py-2"
      >
        <span class="flex min-w-0 items-center gap-2 text-sm">
          <UIcon
            name="i-lucide-wallet"
            class="text-primary size-4 shrink-0"
          />
          <span class="truncate font-mono">{{ shorten(publicKey) }}</span>
        </span>
        <button
          type="button"
          class="text-primary shrink-0 text-sm font-medium hover:underline disabled:opacity-60"
          :disabled="disconnecting"
          @click="handleDisconnect()"
        >
          {{ $t('signin.disconnect') }}
        </button>
      </div>

      <UAlert
        v-if="disconnectFailure"
        :color="disconnectBlocked ? 'warning' : 'error'"
        variant="subtle"
        :icon="disconnectBlocked ? 'i-lucide-lock' : 'i-lucide-circle-alert'"
        :title="disconnectBlocked ? $t('profile.unlinkBlockedTitle') : $t('profile.unlinkFailureTitle')"
        class="text-start"
      >
        <template #description>
          {{ disconnectFailure }}
          <NuxtLink
            v-if="disconnectBlocked"
            to="/budget"
            class="text-primary font-medium underline-offset-4 hover:underline"
          >
            {{ $t('profile.unlinkBlockedAction') }}
          </NuxtLink>
        </template>
      </UAlert>

      <UButton
        :label="connected && publicKey ? $t('signin.withWallet') : $t('signin.continueWithWallet')"
        icon="i-lucide-wallet"
        color="neutral"
        variant="subtle"
        size="lg"
        :loading="walletBusy || signing || connecting"
        :disabled="walletsReady && !walletAvailable"
        block
        @click="submitWallet"
      />

      <UAlert
        v-if="walletFailure"
        color="error"
        variant="subtle"
        icon="i-lucide-circle-alert"
        :description="walletFailure"
      />

      <p
        v-if="walletsReady && !wallets.length"
        class="text-muted text-xs leading-relaxed"
      >
        {{ $t('signin.noWalletLine') }}
        <a
          href="https://phantom.app"
          target="_blank"
          rel="noopener noreferrer"
          class="text-primary font-medium"
        >{{ $t('signin.installPhantom') }}</a>
        {{ $t('signin.or') }}
        <a
          href="https://solflare.io"
          target="_blank"
          rel="noopener noreferrer"
          class="text-primary font-medium"
        >{{ $t('signin.installSolflare') }}</a>{{ $t('signin.afterInstall') }}
      </p>

      <p class="text-muted text-xs leading-relaxed">
        {{ $t('signin.walletHint') }}
      </p>
    </div>

    <p class="text-muted mt-8 text-center text-sm">
      {{ $t('signin.newHere') }}
      <NuxtLink
        :to="{ path: '/signup', query: { next: nextPath } }"
        class="text-primary font-medium"
      >
        {{ $t('signin.createAccount') }}
      </NuxtLink>
    </p>
  </div>
</template>
