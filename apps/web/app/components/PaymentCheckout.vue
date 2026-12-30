<script setup lang="ts">
import { cardDesignClass } from '~/utils/cardDesigns'
import type { SupportedCurrency } from '~/composables/usePaymentApi'
import { checkoutFailure } from '~/utils/checkoutError'
import { shallowRef } from 'vue'
import { linkWalletFor, useLinkWallet, relayedWalletSigningOn } from '~/composables/useLinkWallet'
import { isHandheld, walletBrowseLinks, type WalletBrowseLink } from '~/utils/walletBrowse'

const props = withDefaults(
  defineProps<{
    source?: string
    /**
     * Drawn inside a dialog instead of owning the page: no page height, no
     * footer, and the result goes to whoever opened the dialog rather than
     * being announced over it. The shops subscription buys this way — a
     * two-tap purchase does not need a checkout page behind it.
     */
    embedded?: boolean
    /**
     * Whether a finished payment raises the sheet's own result dialog. Off when
     * embedded, because the dialog's owner has something better to say: the
     * subscription card, now showing the paid period.
     */
    announceResult?: boolean
    /**
     * Whether the sheet draws its own "Powered by" line. Off when the page
     * around it already has one, as a shop's menu does at its foot.
     */
    footer?: boolean
    /**
     * Whether a phone with no wallet here is offered to reopen this page
     * inside Phantom or Solflare. Off on the scan page: what reopens there is
     * the camera, and a wallet's browser cannot open it.
     */
    walletBrowse?: boolean
    /** The currency chosen in the cart, when the invoice offers several. */
    initialCurrency?: SupportedCurrency
    /** The shop being paid, when the page knows it; otherwise the code says. */
    shopId?: string
  }>(),
  { embedded: false, announceResult: true, footer: true, walletBrowse: true }
)

const emit = defineEmits<{ settled: [] }>()

// The shared link is the checkout: one sheet with what is being sold, its
// price, and the single action that pays it. It still has to survive being
// printed, so paper keeps the details and the code and drops every button.
//
// Which action that is depends on the buyer, not on the invoice: a browser
// that can settle it from a monthly allowance pays with no wallet at all, a
// connected wallet asks for one approval, and a browser with no wallet gets
// the list of wallets (on iOS those are deep links into the wallet app).

const { t } = useI18n()
const api = usePaymentApi()
const { ensureSession, user } = useAuth()
const { signinWithWallet } = useWalletAuth()
const {
  prepare: prepareSignIn,
  release: releaseSignIn,
  connectInput,
  sign: signInWithWallet
} = useWalletSignIn()
const route = useRoute()
const { wallets, selectedWallet, selectWallet } = useSolanaWallets()
const { connect, connecting, canConnect, connected, publicKey } = useSolanaWallet()
/**
 * Behind `NUXT_PUBLIC_RELAYED_WALLET_SIGNING` (plan 0022): a deep-link wallet connects
 * through the link client, so the installed iPhone app pays in place instead
 * of handing the checkout to the wallet's browser.
 */
const linkRoad = relayedWalletSigningOn() ? useLinkWallet() : null
/** The wallet the relay last tried, for the handoff when a relayed step fails. */
const linkPicked = shallowRef<{ name: string } | null>(null)
const linkTried = computed(() =>
  linkPicked.value ?? (linkRoad && linkWalletFor(selectedWallet.value) ? selectedWallet.value : null)
)
/** In the installed app, a failed relayed step can still finish in the wallet. */
const offerWalletBrowser = computed(() => Boolean(homeScreenApp && linkTried.value && failure.value))

const {
  payload,
  activePda,
  code,
  record,
  error,
  failure,
  busy,
  signature,
  discount,
  discountInput,
  discountBusy,
  discountError,
  budgetState,
  budgetObstacle,
  holding,
  holdProgress,
  payableLamports,
  payableAmount,
  priceAmount,
  costs,
  costsError,
  options,
  selected,
  selectCurrency,
  offersChoice,
  settled,
  paymentName,
  paymentDescription,
  paymentMemo,
  items,
  canPayFromAllowance,
  canPayWithWallet,
  blockedReason,
  treasuryTokenAccountMissing,
  stage,
  standingIn,
  homeScreenApp,
  checkNow,
  load,
  pay,
  applyDiscount,
  clearDiscount,
  beginHold,
  stopHold
} = usePaymentCheckout(() => props.initialCurrency)

const heading = computed(() => paymentName.value || paymentMemo.value || t('checkout.fallbackHeading'))

const discountOpen = ref(false)

// The buyer can hand the same invoice to another phone — their own wallet's
// scanner, or the person standing next to them — so the code the link is made
// of is one tap away rather than only on paper.
const qrOpen = ref(false)

// The seller chooses this when the code is made and it rides in the payload;
// an unknown or missing value is the plain card.
const cardClass = computed(() => cardDesignClass(payload.value?.design))

// Whether Payvand will pay this settlement's network fee. The relayer pays it on
// every wallet payment, SOL or token, so the sheet says so instead of quoting a
// SOL cost the buyer will never be charged; a payment with no relayer is the
// buyer's own to pay, and keeps the figure.
//
// The same answer says when this caller is paused: several of their
// relayer-paid payments failed on chain after they were signed. The sheet then
// explains why, the wallet button stays off, and a caller who is not signed in
// is offered the account that lifts it (`docs/payment-costs.md`, "Limits").
const networkFeeCovered = ref(false)
const sponsorPause = ref<{ who: 'anonymous' | 'account', until: number } | null>(null)
watch([payload, selected, publicKey], async ([current]) => {
  networkFeeCovered.value = false
  sponsorPause.value = null
  if (!current) return
  try {
    // The wallet, when there is one, names whose payment this is; a buyer who
    // has not connected yet still gets the deployment's own answer.
    const info = await api.getSponsor(publicKey.value ?? undefined)
    networkFeeCovered.value = info.available
    if (info.paused && info.paused_until) {
      sponsorPause.value = { who: info.paused, until: info.paused_until }
    }
  } catch {
    networkFeeCovered.value = false
  }
}, { immediate: true })
const pauseMessage = computed(() =>
  sponsorPause.value ? pausedMessage(sponsorPause.value.who, sponsorPause.value.until) : ''
)
// Signing in brings the buyer back to this same invoice.
const signInPath = computed(() => `/signin?next=${encodeURIComponent(route.fullPath)}`)
const signUpPath = computed(() => `/signup?next=${encodeURIComponent(route.fullPath)}`)

// The result of this visit's payment, announced over the sheet: a settled
// invoice or a refusal, with the code the buyer can read back to the seller.
const resultOpen = ref(false)
const resultKind = ref<'success' | 'error'>('success')
// The address that was actually paid, not the invoice's own id: an invoice
// that takes several currencies has one address per currency, and the seller's
// transaction list is keyed by the one the money went to.
const refCode = computed(() => {
  const paid = record.value?.payment_pda || payload.value?.id
  return paid ? referenceCode(paid) : ''
})
/** The address this payment went to: it follows the currency and any code. */
const paidAddress = computed(() => activePda.value ?? payload.value?.id ?? '')
/** The shop a buyer may rate for this payment; a seller cannot rate their own. */
const ratedShop = computed(() => {
  const invoice = payload.value
  if (!settled.value || !invoice || !paidAddress.value) return ''
  if (user.value && user.value.id === invoice.seller_user) return ''
  return props.shopId || invoice.shop_id || ''
})
// Held here because the card moves from the result dialog to the sheet when the
// dialog closes, and must not ask again for stars already sent.
const shopRating = ref<number | null>(null)
const shopRated = ref(false)
watch(paidAddress, () => {
  shopRating.value = null
  shopRated.value = false
})
const sellerShort = computed(() => {
  const seller = payload.value?.seller ?? ''
  return seller.length > 12 ? `${seller.slice(0, 4)}…${seller.slice(-4)}` : seller
})
const { playSuccess, playFailure, discardPending } = useTransactionSounds()

// A coin the browser refused waits for this sheet's next tap, so it must not
// outlive what it announces: dismissing the result or loading a different
// invoice drops it, and unmounting the sheet (the composable's own scope
// disposal) drops it too. Without that, the tap that left this page would play
// the previous payment's sound on the next one.
watch(resultOpen, (open) => {
  if (!open) discardPending()
})
watch(settled, (isSettled) => {
  if (!isSettled) discardPending()
})

/**
 * Whether this visit saw the invoice unpaid. A link that opens already settled
 * says so on the sheet and stays quiet, because nobody was waiting for a sound
 * by then. A sheet that was open while the money arrived announces it either
 * way: this tab's own send carries a signature, and a payment made in the
 * buyer's wallet app arrives through the poll with none — so the sheet's first
 * load is the guard, not the signature.
 */
const witnessed = ref(false)
watch(stage, (value) => {
  if (value === 'loading') witnessed.value = false
  else if (value !== 'settled') witnessed.value = true
}, { immediate: true })

watch(settled, (isSettled) => {
  if (!isSettled || !witnessed.value) return
  playSuccess()
  // Whoever opened an embedded sheet closes it on this and shows the outcome
  // in its place, so the sheet does not announce over it.
  emit('settled')
  if (!props.announceResult) return
  resultKind.value = 'success'
  resultOpen.value = true
})

watch(failure, (message) => {
  if (!message) return
  playFailure()
  // Embedded, the refusal is already written on the sheet, under the button
  // that caused it.
  if (!props.announceResult) return
  resultKind.value = 'error'
  resultOpen.value = true
})

const successLine = computed(() =>
  sellerShort.value
    ? t('checkout.result.sentLine', { amount: payableLabel.value, seller: sellerShort.value })
    : payableLabel.value
)

const copiedRef = ref(false)

async function copyRefCode() {
  try {
    await navigator.clipboard.writeText(refCode.value)
  } catch {
    return
  }
  copiedRef.value = true
  setTimeout(() => {
    copiedRef.value = false
  }, 2_000)
}

/**
 * The signature proves the payment in both stages — while the receipt catches up
 * and once it has — and in the dialog a buyer may leave on screen after closing
 * the sheet, so what the line says is written once here rather than three times
 * in the template, and none of them can drift from the others.
 */
const signatureProof = computed(() => ({
  signature: signature.value ?? '',
  cluster: payload.value?.cluster ?? '',
  label: t('checkout.settled.signatureLabel'),
  copyLabel: t('checkout.settled.copySignature'),
  copiedLabel: t('common.copied'),
  explorerLabel: t('checkout.settled.explorer')
}))

/**
 * Written once and printed on the sheet: paper has nothing to click, so a printed
 * sheet carries the same facts the screen shows. That includes the code the buyer
 * reads back and, once it is paid, the wallet that paid it — the copy row and its
 * explorer link live in the part of the page the print view hides, so without
 * these rows the paper would describe a payment it cannot be traced from.
 */
interface DetailRow {
  label: string
  value: string
  mono: boolean
  /** A code or an address: it wraps on paper instead of being cut short. */
  wrap?: boolean
}

const detailRows = computed<DetailRow[]>(() => [
  { label: t('checkout.details.seller'), value: String(payload.value?.seller ?? ''), mono: true, wrap: true },
  { label: t('checkout.details.network'), value: networkLabel(payload.value?.cluster || ''), mono: false },
  ...(record.value
    ? [{ label: t('checkout.details.status'), value: statusLabel(record.value.status), mono: false }]
    : []),
  ...(refCode.value
    ? [{ label: t('checkout.referenceCode'), value: refCode.value, mono: true, wrap: true }]
    : []),
  ...(record.value?.settled_by
    ? [{ label: t('checkout.settled.paidByLabel'), value: record.value.settled_by, mono: true, wrap: true }]
    : [])
])

// The invoice is charged in SOL. The figure in brackets is what that price is
// worth in the seller's currency, which travels inside the code — the buyer
// picks nothing. Older codes carry no currency, so the reader's own default
// stands in for it.
const { currency } = useCurrencyPreference()
const rates = useSolRates()
const priceCurrency = computed<FiatCurrency>(() => payload.value?.currency ?? currency.value)

/** The amount as it is charged, in the currency the buyer picked. */
const payableNumber = computed(() =>
  formatPriceAmount(payableAmount.value, selected.value.decimals)
)
const payableLabel = computed(() =>
  `${payableNumber.value} ${currencySymbol(selected.value.currency)}`
)
const priceLabel = computed(() =>
  `${formatPriceAmount(priceAmount.value, selected.value.decimals)} ${currencySymbol(selected.value.currency)}`
)

/**
 * What the charge is worth in fiat. Only SOL has a price to convert: a
 * stablecoin is already denominated in dollars or euros, so an estimate beside
 * "5 USDC" would just repeat the same number in brackets.
 */
const fiatPrice = computed(() => {
  if (selected.value.currency !== 'sol') return null
  return fiatFromLamports(payableLamports.value, rates.value, priceCurrency.value)
})

/**
 * The receipt, priced in whatever the buyer is paying with. Each line's share
 * of the invoice total scales with the total, so switching from SOL to USDC or
 * applying a code moves every line with the amount rather than contradicting it.
 */
const receiptLines = computed(() => {
  const total = items.value.reduce(
    (sum, item) => sum + item.amount_lamports * item.quantity,
    0
  )
  const share = total ? payableAmount.value / total : 1
  return items.value.map(item => ({
    name: item.name,
    quantity: item.quantity,
    amount: `${formatPriceAmount(
      Math.round(item.amount_lamports * item.quantity * share),
      selected.value.decimals
    )} ${currencySymbol(selected.value.currency)}`
  }))
})

/** Wallets that open their own app (iOS/Android) rather than inject a provider. */
function opensApp(wallet: { source?: string, platform?: string }) {
  return wallet.platform === 'mobile' || wallet.source === 'deep-link'
}

function walletLabel(wallet: { name: string, source?: string, platform?: string }) {
  return opensApp(wallet)
    ? t('checkout.wallet.openIn', { wallet: wallet.name })
    : t('checkout.wallet.connect', { wallet: wallet.name })
}

/**
 * iOS opens the wallet's answer in another tab, so the connect that started
 * here can stay pending for ten minutes. On the way back the spinner is wrong,
 * so the buttons come back without it.
 */
const interrupted = ref(false)

/** A wallet answered in this tab with no request left to finish it. */
const { lost: returnLost, forget: forgetReturnLost } = useWalletReturnNotice()

watch(connected, (isConnected) => {
  if (isConnected) forgetReturnLost()
})

function stopWaitingWhenBack() {
  if (document.visibilityState !== 'visible') return
  if (connecting.value && !connected.value) interrupted.value = true
  // Back from a wallet (or anywhere): the invoice may have been paid meanwhile,
  // and the poll slept while the page was hidden.
  checkNow()
}

/**
 * Plan 0030: the installed iPhone app cannot connect a wallet app, because the
 * answer would open in Safari. Picking one reopens this checkout inside that
 * wallet, where connecting and paying happen in one app; when the buyer comes
 * back, the receipt is read here. The wallet used last time goes first.
 */
const pickList = computed(() =>
  homeScreenApp ? rememberedFirst(wallets.value, readLastWallet()) : wallets.value
)

function payInWalletBrowser(wallet: { name: string }) {
  const link = walletBrowserLink(wallet, window.location.href, window.location.origin)
  if (!link) return
  writeLastWallet(wallet.name)
  window.location.assign(link)
}

watch(connecting, (isConnecting) => {
  if (!isConnecting) interrupted.value = false
})

/**
 * Picking a wallet is the decision to pay with it, so once it is connected the
 * payment goes straight to the wallet's approval instead of waiting for a
 * second tap on "Pay". Only for a wallet in this browser (an extension, or the
 * page opened inside the wallet app): a wallet app on a phone is opened by a
 * navigation the browser allows only right after a tap, so there the buyer
 * still presses "Pay" once they are back.
 *
 * The intent expires: a wallet that lands on an allowance stage, a pause, or
 * simply takes too long to become payable never starts a payment unasked.
 */
const PAY_AFTER_CONNECT_MS = 20_000
const payAfterConnect = ref(false)
let payAfterConnectTimer: ReturnType<typeof setTimeout> | undefined

function forgetPayAfterConnect() {
  payAfterConnect.value = false
  if (payAfterConnectTimer) clearTimeout(payAfterConnectTimer)
  payAfterConnectTimer = undefined
}

watch(
  [payAfterConnect, connected, stage, canPayWithWallet, sponsorPause, busy],
  () => {
    if (!payAfterConnect.value || !connected.value || busy.value) return
    if (stage.value !== 'wallet') {
      // An allowance or a device to set up: that stage asks its own question.
      if (stage.value === 'silent' || stage.value === 'setup') forgetPayAfterConnect()
      return
    }
    if (sponsorPause.value) {
      forgetPayAfterConnect()
      return
    }
    if (!canPayWithWallet.value) return
    forgetPayAfterConnect()
    void pay()
  }
)

/**
 * A buyer who is not signed in connects with Sign In With Solana: one approval
 * that connects the wallet and signs Payvand's domain-bound message. A wallet
 * linked to an account signs them in along the way; any other wallet simply
 * pays signed out. The fields are fetched ahead and kept fresh, because an
 * Android wallet has to be opened during the tap.
 */
watch(
  () => !user.value && wallets.value.length > 0 && Boolean(payload.value),
  (ready) => {
    if (ready) void prepareSignIn('signin')
    else releaseSignIn('signin')
  },
  { immediate: true }
)

/** Opens a session for the wallet's account; a wallet with none pays signed out. */
async function signInIfLinked(proof: { address: string, signature: string, nonce: string }) {
  try {
    await signinWithWallet(proof.address, proof.signature, proof.nonce)
  } catch {
    // Not linked to an account (or the API refused): nothing to sign in to.
  }
}

/** The wallet button that is mid-way through Android's one-visit payment. */
const oneVisitWallet = ref<string | null>(null)

/**
 * Android: one Mobile Wallet Adapter visit connects, signs in when the wallet
 * is linked to an account, and approves the payment (`payInOneMobileVisit`).
 */
async function payInOneVisit(wallet: NonNullable<typeof selectedWallet.value>) {
  if (!payload.value) return
  const cluster = payload.value.cluster
  // Already fetched while the page was open: the wallet must launch in the tap.
  const signInInput = !user.value && wallet.capabilities?.signIn
    ? await connectInput('signin')
    : null
  oneVisitWallet.value = wallet.name
  try {
    await payInOneMobileVisit({
      cluster,
      signInInput,
      signIn: signInIfLinked,
      pay: session => pay(undefined, session)
    })
  } catch (cause) {
    const failed = checkoutFailure(cause, t('errors.notSent'))
    // The buyer closed the wallet: nothing went wrong.
    if (failed.code !== 'wallet_rejected') failure.value = failed.message
  } finally {
    oneVisitWallet.value = null
  }
}

async function pick(wallet: NonNullable<typeof selectedWallet.value>) {
  if (linkRoad && linkWalletFor(wallet)) {
    linkPicked.value = wallet
    interrupted.value = false
    forgetReturnLost()
    forgetPayAfterConnect()
    failure.value = ''
    try {
      // The pay button asks for the signature: opening the wallet again
      // needs a fresh tap, as for every wallet that opens its own app.
      await linkRoad.connect(wallet)
    } catch (cause) {
      const failed = checkoutFailure(cause, t('errors.notSent'))
      if (failed.code !== 'wallet_rejected') failure.value = failed.message
    }
    return
  }
  if (homeScreenApp && opensApp(wallet)) {
    failure.value = ''
    payInWalletBrowser(wallet)
    return
  }
  interrupted.value = false
  forgetReturnLost()
  forgetPayAfterConnect()
  failure.value = ''
  // Android opens the wallet once per request, and only from a tap: the whole
  // payment has to fit in one visit.
  if (walletNeedsTapPerRequest(wallet.name) && !connected.value) {
    await payInOneVisit(wallet)
    return
  }
  selectWallet(wallet)
  await nextTick()
  if (!canConnect.value || connected.value) return
  const signInInput = !user.value && wallet.capabilities?.signIn
    ? await connectInput('signin')
    : null
  if (signInInput) {
    try {
      // Connects and signs in with one approval.
      await signInIfLinked(await signInWithWallet(signInInput))
    } catch (cause) {
      if (checkoutFailure(cause, '').code === 'wallet_rejected') return
      // This wallet's sign-in failed for another reason: connect plainly.
      if (!connected.value) await connect()
    }
  } else {
    await connect()
  }
  if (connected.value && !opensApp(wallet)) {
    payAfterConnect.value = true
    payAfterConnectTimer = setTimeout(forgetPayAfterConnect, PAY_AFTER_CONNECT_MS)
  }
}

/**
 * On a phone with no wallet in this browser, the checkout can open itself
 * inside Phantom or Solflare, where connecting and paying happen in one app.
 */
const pageOnPhone = ref<string | null>(null)
const browseLinks = computed<WalletBrowseLink[]>(() => {
  // The installed app's wallet buttons already open the wallet's browser.
  if (!props.walletBrowse || !pageOnPhone.value || homeScreenApp) return []
  // Inside a wallet's browser the wallet is injected (and may register after
  // mount), so the links would only reopen the same page in the same app.
  if (wallets.value.some(wallet => !opensApp(wallet))) return []
  return walletBrowseLinks(pageOnPhone.value)
})

/** Opening the code field is a decision to price this differently first. */
function openDiscount() {
  stopHold()
  discountOpen.value = true
}

onMounted(async () => {
  if (isHandheld(navigator.userAgent)) pageOnPhone.value = window.location.href
  document.addEventListener('visibilitychange', stopWaitingWhenBack)
  if (props.source) await load(props.source)

  await ensureSession()
})

onUnmounted(() => {
  forgetPayAfterConnect()
  document.removeEventListener('visibilitychange', stopWaitingWhenBack)
})

// The same page can be handed a different invoice by a link inside it.
watch(() => props.source, (next) => {
  if (next) void load(next)
})

// The suggested PDF filename is the page title, so the name leads it. An
// embedded sheet sits inside a page that already has a title of its own, and
// renaming that page while a dialog opens would be a surprise.
if (!props.embedded) {
  useSeoMeta({
    title: () => (paymentName.value
      ? t('checkout.metaTitleWithName', { name: paymentName.value })
      : t('checkout.metaTitle'))
  })
}
</script>

<template>
  <!--
    On paper the sheet is the page itself: the card is placed against the
    page box and the brand line against its bottom edge. Sizing anything to
    the viewport would instead be sized to the paper, and a single pixel of
    overhang is enough for the browser to spill a second, empty page.
  -->
  <div
    class="print:block print:bg-default"
    :class="embedded ? '' : 'flex min-h-[100svh] flex-col print:min-h-0'"
  >
    <main
      class="print:fixed print:inset-0 print:flex print:items-center print:justify-center print:bg-default print:p-[12mm]"
      :class="embedded ? '' : 'flex flex-1 items-center justify-center px-5 py-10'"
    >
      <div class="w-full max-w-sm">
        <section
          class="rounded-2xl print:break-inside-avoid print:bg-elevated"
          :class="[cardClass, embedded ? 'p-5' : 'p-6 shadow-sm']"
        >
          <div
            v-if="stage === 'loading'"
            class="flex flex-col items-center gap-4 py-8"
          >
            <div class="aspect-square w-full max-w-[240px] animate-pulse rounded-xl bg-elevated/50" />
            <p class="text-sm text-muted">
              {{ $t('checkout.loading') }}
            </p>
          </div>

          <div
            v-else-if="stage === 'invalid'"
            class="flex flex-col items-center gap-2 py-6 text-center"
          >
            <UIcon
              name="i-lucide-unlink"
              class="size-8 text-muted"
            />
            <h1 class="text-base font-semibold">
              {{ $t('checkout.invalidTitle') }}
            </h1>
            <p class="text-sm text-muted">
              {{ error }}
            </p>
            <NuxtLink
              to="/"
              class="mt-2 text-sm font-medium text-primary underline-offset-4 hover:underline"
            >
              {{ $t('checkout.goHome') }}
            </NuxtLink>
          </div>

          <div
            v-else
            class="flex flex-col items-center text-center"
          >
            <h1 class="max-w-full text-xl font-semibold break-words">
              {{ heading }}
            </h1>
            <p
              v-if="paymentDescription"
              class="mt-1 max-w-full text-sm break-words text-muted"
            >
              {{ paymentDescription }}
            </p>
            <!-- The prices prove the link was not edited, not who made it: the
                 buyer has to see whose wallet is paid before paying it. -->
            <p
              v-if="sellerShort"
              class="mt-1 text-xs text-muted"
            >
              {{ $t('checkout.details.seller') }}
              <bdi
                class="font-mono"
                :title="payload?.seller"
              >{{ sellerShort }}</bdi>
            </p>

            <!-- What the money is for, line by line. A receipt the customer can
                 check before paying beats a single total they have to trust. -->
            <div
              v-if="receiptLines.length"
              class="mt-4 w-full max-w-sm rounded-xl border border-default text-start"
            >
              <ul class="divide-y divide-default">
                <li
                  v-for="(line, index) in receiptLines"
                  :key="index"
                  class="flex items-baseline justify-between gap-3 px-3 py-2 text-sm"
                >
                  <span class="min-w-0 break-words">
                    <span class="text-muted">{{ line.quantity }} ×</span> {{ line.name }}
                  </span>
                  <span class="shrink-0 text-muted tabular-nums">{{ line.amount }}</span>
                </li>
              </ul>
              <div class="flex items-baseline justify-between gap-3 border-t border-default px-3 py-2 text-sm font-medium">
                <span>{{ $t('checkout.total') }}</span>
                <span class="tabular-nums">{{ payableLabel }}</span>
              </div>
            </div>

            <!-- The seller decides which currencies this invoice takes; the
                 buyer only chooses among them. -->
            <div
              v-if="offersChoice"
              class="mt-4 flex flex-wrap items-center justify-center gap-2 print:hidden"
            >
              <UButton
                v-for="option in options"
                :key="option.currency"
                :label="currencySymbol(option.currency)"
                size="sm"
                :color="selected.currency === option.currency ? 'primary' : 'neutral'"
                :variant="selected.currency === option.currency ? 'solid' : 'outline'"
                @click="selectCurrency(option.currency)"
              />
            </div>

            <div class="mt-6 flex flex-col items-center gap-1">
              <UBadge
                v-if="discount"
                color="success"
                variant="subtle"
                size="sm"
              >
                {{ $t('checkout.discount.off', { percent: discount.percent_off }) }}
              </UBadge>
              <p class="flex flex-wrap items-baseline justify-center gap-x-2 text-4xl font-bold tabular-nums">
                {{ payableNumber }}
                <span class="text-xl font-semibold text-muted">{{ currencySymbol(selected.currency) }}</span>
                <span
                  v-if="fiatPrice"
                  class="text-base font-normal text-muted"
                >
                  (≈ {{ fiatPrice }})
                </span>
              </p>
              <p
                v-if="discount"
                class="text-sm text-muted tabular-nums"
              >
                <span class="line-through">{{ priceLabel }}</span>
              </p>

              <!--
                What the price does not include. Both settles take the fee out
                of the seller's side and refund the record rents from the
                treasury, and on a token payment the relayer pays the network
                fee out of Payvand's own cut — so the only line left is the
                buyer's, and only when nothing will sponsor it.
              -->
              <dl
                v-if="costs"
                class="mt-2 flex w-full max-w-xs flex-col gap-0.5 text-xs text-muted tabular-nums"
              >
                <div
                  v-if="costs.payerPays > costs.amount"
                  class="flex items-baseline justify-between gap-4"
                >
                  <dt>{{ $t('checkout.protocolFee') }}</dt>
                  <dd>
                    ≈ {{ formatPriceAmount(costs.payerPays - costs.amount, selected.decimals) }}
                    {{ currencySymbol(selected.currency) }}
                  </dd>
                </div>
                <div class="flex items-baseline justify-between gap-4">
                  <dt>{{ $t('checkout.networkFee') }}</dt>
                  <dd v-if="networkFeeCovered">
                    {{ $t('checkout.networkFeeCovered') }}
                  </dd>
                  <dd v-else>
                    ≈ {{ formatPriceAmount(costs.sponsorshipFee, 9) }} SOL
                  </dd>
                </div>
              </dl>
              <!--
                A token invoice can only pay into an account the seller already
                opened: creating one inside someone else's settlement would hand
                them rent, so the page says so instead of quoting a fee for it.
              -->
              <p
                v-if="treasuryTokenAccountMissing"
                class="mt-1 max-w-xs text-xs text-warning"
              >
                {{ $t('checkout.treasuryTokenAccountMissing') }}
              </p>
              <p
                v-else-if="costs && costs.sellerTokenAccountRent > 0"
                class="mt-1 max-w-xs text-xs text-warning"
              >
                {{ $t('checkout.sellerTokenAccountMissing') }}
              </p>
              <p
                v-else-if="costsError"
                class="mt-2 max-w-xs text-xs text-warning"
              >
                {{ costsError }}
              </p>
            </div>

            <!--
              The one action, chosen by what this browser can do — never by
              what the seller would prefer it to do.
            -->
            <div class="mt-6 w-full print:hidden">
              <div
                v-if="stage === 'settled'"
                class="flex flex-col gap-3"
              >
                <!-- The sheet is centred, and text alignment is inherited: without
                     `text-start` the title centres itself in the text column
                     while the icon stays at the left edge. -->
                <UAlert
                  color="success"
                  variant="subtle"
                  icon="i-lucide-circle-check"
                  :title="$t('checkout.settled.title')"
                  :description="$t('checkout.settled.description')"
                  class="text-start"
                />
                <!-- The code stays on the sheet too, not only in the result
                     dialog the buyer may have already dismissed. -->
                <!-- The code and the wallet that paid copy the same way the
                     signature does: shortened on the screen, whole on paper. -->
                <CopyField
                  v-if="refCode"
                  :label="$t('checkout.referenceCode')"
                  :value="refCode"
                  :copy-label="$t('checkout.result.copyCode')"
                  :copied-label="$t('common.copied')"
                />
                <SignatureProof
                  v-if="signature"
                  v-bind="signatureProof"
                />
                <CopyField
                  v-else-if="record?.settled_by"
                  :label="$t('checkout.settled.paidByLabel')"
                  :value="record.settled_by"
                  :keep="6"
                  :copy-label="$t('checkout.settled.copyWallet')"
                  :copied-label="$t('common.copied')"
                />
                <ShopMenuRating
                  v-if="ratedShop && !resultOpen"
                  :key="paidAddress"
                  v-model:rating="shopRating"
                  v-model:saved="shopRated"
                  :shop-id="ratedShop"
                  :invoice-id="paidAddress"
                  class="text-start"
                />
              </div>

              <!--
                A one-time link lapses: past its window nothing is offered, and
                the sheet says why instead of leaving a button that could only
                fail on chain.
              -->
              <UAlert
                v-else-if="stage === 'expired'"
                color="warning"
                variant="subtle"
                icon="i-lucide-clock"
                :title="$t('checkout.expired.title')"
                :description="$t('checkout.expired.description', { hours: INVOICE_EXPIRY_HOURS })"
                class="text-start"
              />

              <!--
                The send is confirmed, but the record the page reads comes from
                the API and has not caught up with it. Another press in that
                window would only be rejected on chain, so the button stays away
                until the receipt lands.
              -->
              <div
                v-else-if="stage === 'confirming'"
                class="flex flex-col gap-2"
              >
                <div
                  class="flex items-center justify-center gap-2 rounded-xl border border-default px-4 py-3"
                >
                  <UIcon
                    name="i-lucide-loader-circle"
                    class="size-4 animate-spin"
                    aria-hidden="true"
                  />
                  <span class="text-sm text-muted">{{ $t('checkout.confirming') }}</span>
                </div>
                <!-- The chain already has this payment, so the signature is the
                     buyer's proof of it while the receipt is slow — the same
                     line the settled view keeps once the record arrives. -->
                <SignatureProof
                  v-if="signature"
                  v-bind="signatureProof"
                />
              </div>

              <!--
                Paying from the allowance sends without a wallet approval, so
                the press is the consent: the button has to be held for the
                whole count, and letting go sends and charges nothing.
              -->
              <template v-else-if="stage === 'silent'">
                <HoldToPayButton
                  :label="$t('checkout.hold.label', { amount: payableLabel })"
                  :holding-label="$t('checkout.hold.holding')"
                  :holding="holding"
                  :progress="holdProgress"
                  :loading="busy"
                  :disabled="!canPayFromAllowance"
                  :hint="$t('checkout.hold.hint')"
                  :blocked-reason="
                    treasuryTokenAccountMissing ? $t('checkout.hold.blocked') : ''
                  "
                  @start="beginHold"
                  @stop="stopHold"
                />
              </template>

              <!-- A connected wallet: one tap, straight to its approval. -->
              <template v-else-if="stage === 'wallet'">
                <UButton
                  :label="$t('checkout.pay', { amount: payableLabel })"
                  icon="i-lucide-wallet"
                  :loading="busy"
                  :disabled="!canPayWithWallet || Boolean(sponsorPause)"
                  block
                  @click="pay()"
                />
                <div
                  v-if="sponsorPause"
                  class="mt-2 flex flex-col gap-2"
                >
                  <p class="text-xs text-warning">
                    {{ pauseMessage }}
                  </p>
                  <div
                    v-if="sponsorPause.who === 'anonymous'"
                    class="flex flex-wrap gap-2"
                  >
                    <UButton
                      :to="signInPath"
                      :label="$t('app.auth.signIn')"
                      icon="i-lucide-log-in"
                      size="sm"
                    />
                    <UButton
                      :to="signUpPath"
                      :label="$t('app.auth.signUp')"
                      color="neutral"
                      variant="soft"
                      size="sm"
                    />
                  </div>
                </div>
                <p
                  v-else-if="blockedReason"
                  class="mt-2 text-xs text-warning"
                >
                  {{ blockedReason }}
                </p>
                <p
                  v-else
                  class="mt-2 text-xs text-muted"
                >
                  {{ $t('checkout.walletHint', { wallet: selectedWallet?.name || $t('checkout.yourWallet') }) }}
                </p>
                <UAlert
                  v-if="budgetObstacle"
                  color="warning"
                  variant="subtle"
                  icon="i-lucide-circle-alert"
                  :title="$t('checkout.obstacleTitle')"
                  :description="budgetObstacle"
                  class="mt-3 text-start"
                />
                <div
                  v-else-if="!budgetState"
                  class="mt-3 rounded-xl border border-dashed border-default p-3 text-start"
                >
                  <p class="text-xs font-medium">
                    {{ $t('checkout.allowanceOffer.title') }}
                  </p>
                  <p class="mt-1 text-xs text-muted">
                    {{ $t('checkout.allowanceOffer.description') }}
                  </p>
                  <UButton
                    to="/budget"
                    :label="$t('checkout.allowanceOffer.action')"
                    color="primary"
                    variant="soft"
                    size="xs"
                    class="mt-2"
                  />
                </div>
              </template>

              <!-- A budget exists, but this device cannot sign for it yet. -->
              <div
                v-else-if="stage === 'setup'"
                class="flex flex-col gap-2 text-start"
              >
                <UAlert
                  color="info"
                  variant="subtle"
                  icon="i-lucide-key-round"
                  :title="$t('checkout.deviceSetup.title')"
                  :description="$t('checkout.deviceSetup.description')"
                />
                <UButton
                  to="/budget"
                  :label="$t('checkout.deviceSetup.action')"
                  block
                />
                <!-- The installed app has no wallet to pay with here. -->
                <UButton
                  v-if="!standingIn"
                  :label="$t('checkout.payWith', { wallet: selectedWallet?.name || $t('checkout.yourWallet') })"
                  :loading="busy"
                  :disabled="!canPayWithWallet || Boolean(sponsorPause)"
                  color="neutral"
                  variant="soft"
                  block
                  @click="pay()"
                />
                <div
                  v-if="sponsorPause"
                  class="mt-2 flex flex-col gap-2"
                >
                  <p class="text-xs text-warning">
                    {{ pauseMessage }}
                  </p>
                  <div
                    v-if="sponsorPause.who === 'anonymous'"
                    class="flex flex-wrap gap-2"
                  >
                    <UButton
                      :to="signInPath"
                      :label="$t('app.auth.signIn')"
                      icon="i-lucide-log-in"
                      size="sm"
                    />
                    <UButton
                      :to="signUpPath"
                      :label="$t('app.auth.signUp')"
                      color="neutral"
                      variant="soft"
                      size="sm"
                    />
                  </div>
                </div>
                <p
                  v-else-if="blockedReason"
                  class="text-xs text-warning"
                >
                  {{ blockedReason }}
                </p>
              </div>

              <!-- Nothing connected: the wallets this browser can offer. -->
              <div
                v-else-if="stage === 'pick'"
                class="flex flex-col gap-2"
              >
                <!-- A wallet that answered here with no request to finish it:
                     the connect cannot complete in this tab, so say so. -->
                <UAlert
                  v-if="returnLost && !connected"
                  color="warning"
                  variant="subtle"
                  icon="i-lucide-unplug"
                  :title="$t('wallet.returnLostTitle')"
                  :description="$t('wallet.returnLost')"
                  class="text-start"
                />
                <p class="text-sm font-medium">
                  {{ $t('checkout.pick.title') }}
                </p>
                <p
                  v-if="homeScreenApp && wallets.length"
                  class="text-xs text-muted"
                >
                  {{ $t('checkout.pick.payInWallet') }}
                </p>
                <UButton
                  v-for="wallet in pickList"
                  :key="wallet.name"
                  :label="walletLabel(wallet)"
                  color="primary"
                  variant="soft"
                  block
                  :loading="oneVisitWallet === wallet.name || (connecting && !interrupted && selectedWallet?.name === wallet.name)"
                  @click="pick(wallet)"
                />
                <p
                  v-if="!wallets.length"
                  class="text-xs text-muted"
                >
                  {{ $t('checkout.pick.none') }}
                </p>
                <template v-if="browseLinks.length">
                  <p class="mt-2 text-xs text-muted">
                    {{ $t('checkout.pick.browseHint') }}
                  </p>
                  <UButton
                    v-for="link in browseLinks"
                    :key="link.wallet"
                    :to="link.href"
                    :label="$t('checkout.pick.browseIn', { wallet: link.wallet })"
                    icon="i-lucide-external-link"
                    color="neutral"
                    variant="soft"
                    block
                  />
                </template>
              </div>

              <UAlert
                v-if="failure"
                color="error"
                variant="subtle"
                icon="i-lucide-circle-alert"
                :title="$t('checkout.failureTitle')"
                :description="failure"
                class="mt-3 text-start"
              />
              <UButton
                v-if="offerWalletBrowser"
                :label="$t('wallet.finishInWalletInstead', { wallet: linkTried!.name })"
                icon="i-lucide-external-link"
                color="neutral"
                variant="outline"
                size="sm"
                class="mt-2"
                @click="payInWalletBrowser(linkTried!)"
              />
              <p
                v-if="['silent', 'wallet', 'setup', 'pick'].includes(stage)"
                class="mt-3 text-center text-xs text-muted"
              >
                {{ $t('checkout.safeLine') }}
              </p>
            </div>

            <!-- Priced by a code: one typed here, on an invoice whose seller
                 invited it. The flag is the seller's own answer, so the page
                 asks nothing else of the invoice. -->
            <div
              v-if="payload?.seller_user && payload?.allow_discounts && !discount && !settled"
              class="mt-3 w-full print:hidden"
            >
              <UButton
                v-if="!discountOpen"
                :label="$t('checkout.discount.haveCode')"
                color="neutral"
                variant="ghost"
                size="xs"
                @click="openDiscount"
              />
              <div
                v-else
                class="flex items-start gap-2"
              >
                <UInput
                  v-model="discountInput"
                  class="flex-1"
                  size="sm"
                  :placeholder="$t('checkout.discount.placeholder')"
                  :maxlength="32"
                  @focus="stopHold"
                />
                <UButton
                  :label="$t('checkout.discount.apply')"
                  size="sm"
                  :loading="discountBusy"
                  :disabled="discountInput.trim().length < 3"
                  @click="applyDiscount()"
                />
              </div>
              <UAlert
                v-if="discountError"
                color="error"
                variant="subtle"
                icon="i-lucide-circle-alert"
                :description="discountError"
                class="mt-2 text-start"
              />
            </div>

            <!-- The invoice's own code was refused: there is no field to say it
                 under, and the price above is the full one. -->
            <UAlert
              v-else-if="discountError && !discount && !settled"
              color="warning"
              variant="subtle"
              icon="i-lucide-circle-alert"
              :description="discountError"
              class="mt-3 text-start print:hidden"
            />

            <!-- The badge is the text and Remove is the action: on a phone the
                 action drops below it rather than squeezing onto the same row. -->
            <div
              v-if="discount && !settled"
              class="mt-2 flex flex-col items-center gap-2 print:hidden sm:flex-row sm:flex-wrap sm:justify-center"
            >
              <UBadge
                color="success"
                variant="subtle"
              >
                {{ $t('checkout.discount.badge', { code: discount.code, percent: discount.percent_off }) }}
              </UBadge>
              <UButton
                :label="$t('checkout.discount.remove')"
                color="neutral"
                variant="ghost"
                size="xs"
                @click="clearDiscount"
              />
            </div>

            <!-- The buyer's own hand-off: the same link as a code for another
                 device to scan, without leaving the page. -->
            <div class="mt-4 print:hidden">
              <UButton
                v-if="code"
                :label="$t('checkout.qrShow')"
                icon="i-lucide-qr-code"
                color="neutral"
                variant="soft"
                size="sm"
                @click="qrOpen = true"
              />
            </div>

            <!-- Paper has nothing to click, so the code and the invoice's
                 identifiers are always printed. -->
            <div class="mt-6 hidden w-full print:block">
              <div class="mx-auto w-full max-w-[240px]">
                <PaymentQr
                  :payload="code"
                  :size="240"
                />
              </div>
              <dl class="mt-4 w-full space-y-1 text-xs text-muted">
                <div
                  v-for="row in detailRows"
                  :key="row.label"
                  class="flex justify-between gap-3"
                >
                  <dt class="shrink-0 whitespace-nowrap">
                    {{ row.label }}
                  </dt>
                  <dd
                    class="min-w-0 text-end"
                    :class="[row.mono ? 'font-mono' : '', row.wrap ? 'break-all' : 'truncate']"
                  >
                    {{ row.value }}
                  </dd>
                </div>
              </dl>
            </div>
          </div>
        </section>

        <!--
          An action belonging to whichever page opened the sheet — the
          scanner's "Scan another", say. Kept out of the row below so it still
          shows when no invoice could be read, which is when it matters most.
        -->
        <div
          v-if="$slots.actions && stage !== 'loading'"
          class="mt-3 flex flex-wrap items-center justify-center gap-2 print:hidden"
        >
          <slot name="actions" />
        </div>
      </div>
    </main>

    <!--
      The outcome of the payment just made, in one screen. Unmounted on close
      so its entrance plays again if the buyer pays a second time.
    -->
    <UModal
      v-model:open="resultOpen"
      :transition="false"
      unmount-on-hide
      :ui="{ content: 'max-w-sm' }"
    >
      <template #body>
        <div
          v-if="resultKind === 'success'"
          class="flex flex-col items-center gap-3 text-center"
        >
          <div
            class="relative grid size-18 place-items-center rounded-full bg-success/10 text-success animate-pay-result-pop motion-reduce:animate-none"
          >
            <PayResultMark
              state="success"
              class="size-16"
            />
            <span
              class="absolute inset-0 rounded-full border-2 border-current opacity-0 animate-pay-result-halo motion-reduce:hidden"
              aria-hidden="true"
            />
          </div>
          <p
            class="text-lg font-semibold animate-pay-rise-1 motion-reduce:animate-none"
          >
            {{ $t('checkout.result.sent') }}
          </p>
          <p
            class="text-sm text-muted animate-pay-rise-1 motion-reduce:animate-none"
          >
            {{ successLine }}
          </p>

          <div
            class="mt-1 w-full rounded-xl border border-default p-3 animate-pay-rise-2 motion-reduce:animate-none"
          >
            <p class="text-xs text-muted">
              {{ $t('checkout.referenceCode') }}
            </p>
            <p
              class="font-mono text-2xl font-semibold tracking-[0.2em] animate-pay-result-code motion-reduce:animate-none"
            >
              {{ refCode }}
            </p>
            <p class="mt-1 text-xs text-muted">
              {{ $t('checkout.result.readToSeller') }}
            </p>
          </div>

          <!-- The sheet's proof, repeated here: a buyer who closes the dialog and
               keeps only this screen must still be able to open the payment. -->
          <SignatureProof
            v-if="signature"
            v-bind="signatureProof"
            class="w-full animate-pay-rise-3 motion-reduce:animate-none"
          />

          <ShopMenuRating
            v-if="ratedShop"
            :key="paidAddress"
            v-model:rating="shopRating"
            v-model:saved="shopRated"
            :shop-id="ratedShop"
            :invoice-id="paidAddress"
            class="w-full text-start animate-pay-rise-3 motion-reduce:animate-none"
          />

          <div
            class="mt-1 flex w-full gap-2 animate-pay-rise-3 motion-reduce:animate-none"
          >
            <UButton
              :icon="copiedRef ? 'i-lucide-check' : 'i-lucide-copy'"
              :label="copiedRef ? $t('common.copied') : $t('checkout.result.copyCode')"
              color="neutral"
              variant="soft"
              class="flex-1 justify-center"
              @click="copyRefCode"
            />
            <UButton
              :label="$t('common.done')"
              class="flex-1 justify-center"
              @click="resultOpen = false"
            />
          </div>
        </div>

        <div
          v-else
          class="flex flex-col items-center gap-3 text-center"
        >
          <div
            class="relative grid size-18 place-items-center rounded-full bg-error/10 text-error animate-pay-result-pop-error motion-reduce:animate-none"
          >
            <PayResultMark
              state="error"
              class="size-16"
            />
          </div>
          <p
            class="text-lg font-semibold animate-pay-rise-1 motion-reduce:animate-none"
          >
            {{ $t('checkout.result.failed') }}
          </p>
          <p
            class="text-sm text-muted animate-pay-rise-2 motion-reduce:animate-none"
          >
            {{ failure }}
          </p>
          <div
            class="mt-1 w-full animate-pay-rise-3 motion-reduce:animate-none"
          >
            <UButton
              :label="$t('common.close')"
              block
              @click="resultOpen = false"
            />
          </div>
        </div>
      </template>
    </UModal>

    <UModal
      v-model:open="qrOpen"
      :title="$t('checkout.qrTitle')"
      :description="$t('checkout.qrHint')"
    >
      <template #body>
        <PaymentQr
          v-if="code"
          :payload="code"
          :size="320"
        />
      </template>
    </UModal>

    <footer
      v-if="!embedded && footer"
      class="border-t border-default px-5 py-5 text-center text-xs text-muted print:fixed print:inset-x-0 print:bottom-0 print:bg-default print:py-[8mm]"
    >
      {{ $t('checkout.poweredBy') }}
      <NuxtLink
        to="/"
        class="font-medium text-primary underline-offset-4 hover:underline"
      >
        {{ $t('app.brandWord.lead') }}{{ $t('app.brandWord.rest') }}
      </NuxtLink>
    </footer>
  </div>
</template>
