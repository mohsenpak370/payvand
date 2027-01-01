<script setup lang="ts">
import { kidsPracticePath, kidsStakePath } from '#shared/kids'
import {
  clearKidsCircleFaucetOpened,
  kidsCircleFaucetOpened,
  markKidsCircleFaucetOpened
} from '~/utils/kidsProfile'
import { openKidsWallet, type KidsWallet } from '~/utils/kidsWallet'

const route = useRoute()
const router = useRouter()
const { profile, completeLab } = useKidsMode()
const { balance: readBalance } = useKidsPayment()

/** Always set here: `kids.vue` shows the first screen until it is. */
const currency = computed(() => profile.value?.currency ?? 'usdc')

const wallet = shallowRef<KidsWallet | null>(null)
const walletFailed = ref(false)
/** Null until the chain has answered; 0 is an answer. */
const balance = ref<number | null>(null)
const balanceFailed = ref(false)

/** A code opened as a link lands here with the invoice in the address. */
const link = ref(route.query.payment ? route.fullPath : '')
const doing = ref<'ask' | 'pay' | null>(link.value ? 'pay' : null)

async function openWallet() {
  walletFailed.value = false
  try {
    wallet.value = await openKidsWallet()
  } catch {
    walletFailed.value = true
    return
  }
  await refresh()
}

async function refresh() {
  if (!wallet.value) return
  try {
    balance.value = await readBalance(wallet.value.address, currency.value) ?? 0
    balanceFailed.value = false
    if (balance.value > 0) {
      const beforeCircle = kidsCircleFaucetOpened()
      if (beforeCircle !== null && balance.value > beforeCircle) {
        clearKidsCircleFaucetOpened()
        completeLab('wallet-ready', 'faucet-used')
      } else {
        completeLab('wallet-ready')
      }
    }
  } catch {
    balanceFailed.value = true
  }
}

/** Circle's page opens in another tab; the badge comes when the money is here. */
function circleFaucetOpened() {
  markKidsCircleFaucetOpened(balance.value ?? 0)
}

/** Coming back from Circle's page or another tab shows money that just arrived. */
function onVisibilityChange() {
  if (document.visibilityState === 'visible') void refresh()
}

let left = false
onBeforeUnmount(() => {
  left = true
  document.removeEventListener('visibilitychange', onVisibilityChange)
})

/** Money that just moved can take a moment to show, so this looks a few times. */
async function refreshUntilChanged() {
  const before = balance.value
  for (let look = 0; look < 5 && !left; look++) {
    await refresh()
    if (balance.value !== before) return
    await new Promise(resolve => setTimeout(resolve, 2_000))
  }
}

function payHere(path: string) {
  link.value = path
  doing.value = 'pay'
}

/** Back to the camera, and out of the link that opened this page. */
function forgetLink() {
  link.value = ''
  if (route.query.payment) void router.replace(kidsPracticePath())
}

function choose(next: 'ask' | 'pay') {
  forgetLink()
  doing.value = next
}

// Another code opened while this page is already on screen.
watch(() => route.fullPath, (path) => {
  if (route.query.payment) payHere(path)
})

onMounted(() => {
  document.addEventListener('visibilitychange', onVisibilityChange)
  void openWallet()
})
</script>

<template>
  <div class="flex flex-col gap-6">
    <h1 class="text-3xl font-bold">
      {{ $t('kids.practice.title') }}
    </h1>

    <UAlert
      v-if="walletFailed"
      color="warning"
      variant="subtle"
      icon="i-lucide-lightbulb"
      :title="$t('kids.practice.noWallet')"
      :actions="[{ label: $t('kids.retry'), onClick: () => openWallet() }]"
    />
    <USkeleton
      v-else-if="!wallet"
      class="h-40 w-full"
    />

    <template v-else>
      <UCard>
        <div class="flex items-center justify-between gap-3">
          <div>
            <p class="text-muted font-medium">
              {{ $t('kids.practice.balance') }}
            </p>
            <p class="text-4xl font-bold tabular-nums">
              {{ balance === null ? '…' : formatPriceAmount(balance, 6) }}
              <span class="text-xl">{{ currency.toUpperCase() }}</span>
            </p>
            <p
              v-if="balanceFailed"
              role="alert"
              class="text-warning mt-1 text-sm"
            >
              {{ $t('kids.practice.balanceError') }}
            </p>
          </div>
          <UButton
            size="xl"
            color="neutral"
            variant="ghost"
            icon="i-lucide-refresh-cw"
            :aria-label="$t('kids.practice.refresh')"
            @click="refresh()"
          />
        </div>
      </UCard>

      <div class="grid grid-cols-2 gap-3">
        <UButton
          size="xl"
          block
          icon="i-lucide-qr-code"
          :variant="doing === 'ask' ? 'solid' : 'soft'"
          :aria-pressed="doing === 'ask'"
          :label="$t('kids.ask.title')"
          @click="choose('ask')"
        />
        <UButton
          size="xl"
          block
          icon="i-lucide-scan-line"
          :variant="doing === 'pay' ? 'solid' : 'soft'"
          :aria-pressed="doing === 'pay'"
          :label="$t('kids.pay.title')"
          @click="choose('pay')"
        />
      </div>

      <KidsAskCard
        v-if="doing === 'ask'"
        :wallet="wallet.address"
        :currency="currency"
        @paid="refreshUntilChanged"
        @pay-here="payHere"
      />
      <KidsPayCard
        v-else-if="doing === 'pay'"
        :key="link"
        :wallet="wallet"
        :currency="currency"
        :link="link"
        @paid="refreshUntilChanged"
        @reset="forgetLink"
      />

      <KidsMoneyCard
        :wallet="wallet.address"
        :currency="currency"
        @received="refreshUntilChanged"
        @faucet="circleFaucetOpened"
      />

      <UButton
        :to="kidsStakePath()"
        size="xl"
        block
        color="neutral"
        variant="outline"
        icon="i-lucide-server"
        :label="$t('kids.lesson.tryStake')"
      />
    </template>
  </div>
</template>
