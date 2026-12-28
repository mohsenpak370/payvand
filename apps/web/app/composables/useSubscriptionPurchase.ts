import type { SupportedCurrency } from './usePaymentApi'
import type { SubscriptionQuote, SubscriptionStatus } from './useSubscription'
import { onAccountChange } from './auth/session'
import { peekSessionSigner } from './useSessionKey'
import { coveredCurrency, orderedQuotes } from '~/utils/subscriptionQuotes'

/**
 * The shops subscription as a purchase: where the account stands, what the plan
 * costs in each currency, and the two steps that buy it.
 *
 * Shared state, because the shops page shows the same purchase twice — the card
 * at the top of the page and, when no subscription is active, the offer inside
 * the New shop dialog. One status, one invoice, one navigation, whichever of the
 * two the person uses.
 */
/**
 * A confirm is worth retrying only while the cluster may still be finalizing the
 * payment. A refusal that says the amount or the invoice is wrong is final.
 */
function subscriptionRetryable(error: unknown): boolean {
  const message = error instanceof Error ? error.message : String(error ?? '')
  return /not settled|not been found|not found|still confirming/i.test(message)
}

const status = shallowRef<SubscriptionStatus | null>(null)
const loading = ref(false)
const failure = ref('')
const paying = ref<SupportedCurrency | ''>('')
/**
 * The currencies this device can settle with no wallet popup: an allowance that
 * covers the quote *and* the session key that signs for it on this browser.
 * The checkout applies the same test before it offers its silent path.
 */
const silent = ref<Partial<Record<SupportedCurrency, boolean>>>({})
/**
 * The invoice whose checkout is open, as the payment sheet reads it, and the
 * currency it was priced in. Held here rather than in a component because the
 * card and the New shop dialog both start the same purchase, and only one
 * sheet may be open at a time.
 */
const checkout = shallowRef<{ source: string, currency: SupportedCurrency } | null>(null)
let inflight: Promise<void> | null = null
/** Bumped when the account changes, so an answer for the last one is dropped. */
let account = 0

onAccountChange(() => {
  account += 1
  inflight = null
  status.value = null
  loading.value = false
  failure.value = ''
  paying.value = ''
  silent.value = {}
  checkout.value = null
})

export function useSubscriptionPurchase() {
  const api = useSubscription()
  const budget = useBudget()
  const wallet = useSolanaWallet()
  const { t } = useI18n()
  const cluster = useRuntimeConfig().public.cluster as string

  /**
   * The first currency a silent payment can actually settle, which is the one
   * worth offering first. A balance alone is not enough: without this device's
   * budget session key the checkout still opens the wallet, so a currency it
   * cannot sign for is a plain price like the others.
   */
  const covered = computed<SupportedCurrency | null>(() =>
    coveredCurrency(status.value?.quotes ?? [], silent.value)
  )

  /** The plan's prices, with the one an allowance already covers first. */
  const quotes = computed<SubscriptionQuote[]>(() =>
    orderedQuotes(status.value?.quotes ?? [], covered.value)
  )

  const active = computed(() => Boolean(status.value?.active))
  const expired = computed(() => Boolean(status.value?.expired))
  const inGrace = computed(() => Boolean(status.value?.in_grace))
  const shopAccess = computed(() => Boolean(status.value?.shop_access))

  /** One currency's price, in the money the person hands over. */
  function priceLabel(quote: SubscriptionQuote): string {
    return quote.currency === 'sol'
      ? `${lamportsToSol(quote.amount)} SOL`
      : `${formatTokenAmount(quote.amount, 6)} ${currencySymbol(quote.currency)}`
  }

  /**
   * Works out, per currency, whether this device can pay the quote without a
   * wallet: the allowance must exist, this browser must hold the session key
   * that allowance names, and the allowance must say it covers this amount —
   * the same three checks `useCheckoutBudget` makes before it offers its silent
   * button. Anything short of all three is no badge and no reordering.
   */
  async function readAllowance(): Promise<void> {
    const reader = account
    silent.value = {}
    const buyer = wallet.publicKey.value
    if (!buyer || !status.value?.rates_available) return

    const found: Partial<Record<SupportedCurrency, boolean>> = {}
    for (const quote of status.value.quotes) {
      try {
        if (quote.currency === 'sol') {
          const state = await budget.loadBudget(buyer)
          if (!state) continue
          const session = await peekSessionSigner(state.buyer)
          const ready = Boolean(session && session.address === state.sessionKey)
          found.sol = ready && !(await budget.silentPaymentObstacle(state, quote.amount))
          continue
        }

        const mint = mintForCurrency(quote.currency, cluster)
        if (!mint) continue
        const state = await budget.loadTokenBudget(buyer, mint)
        if (!state) continue
        const session = await peekSessionSigner(state.buyer)
        const ready = Boolean(session && session.address === state.sessionKey)
        found[quote.currency] = ready
          && !(await budget.tokenBudgetObstacle(state, quote.amount))
      } catch {
        // A read that fails means no suggestion for that currency, not a broken
        // page: its price is still offered, and the wallet can still pay it.
      }
    }
    if (reader === account) silent.value = found
  }

  /**
   * The status, confirming a payment this browser left behind on the way back.
   *
   * The confirm is retried: paying sends the seller to the checkout, and coming
   * back a second later the cluster may not have finalized the invoice yet, which
   * the API answers as "not settled yet". Giving up there is what left a paid
   * subscription looking inactive and lost the invoice id with it, so the id is
   * kept until the API has actually recorded the period.
   */
  async function read(): Promise<void> {
    const reader = account
    const keep = (next: SubscriptionStatus) => {
      if (reader === account) status.value = next
    }
    loading.value = true
    failure.value = ''
    try {
      const pending = api.peekPending()
      if (!pending) {
        keep(await api.status())
        return
      }

      for (let attempt = 0; attempt < 8; attempt += 1) {
        // The next account must not confirm this one's payment.
        if (reader !== account) return
        try {
          keep(await api.confirm(pending))
          api.clearPending()
          return
        } catch (error) {
          const message = apiErrorMessage(error, '')
          // An invoice this server never issued can never be recorded — a
          // database restored from a backup, say. Forget the id instead of
          // asking about it on every page from now on.
          if (/was not created here/i.test(message)) {
            api.clearPending()
            keep(await api.status())
            return
          }
          // A refusal that is not about settlement is final: no retry can fix
          // it, and it must not be silent — a month that was paid for and
          // refused is the one failure worth reading. The id stays pending so
          // the server can still record the period once it agrees.
          if (!subscriptionRetryable(error)) {
            if (reader === account) failure.value = message
            keep(await api.status())
            return
          }
          if (attempt === 7) {
            // Still not settled after the last wait: the cluster is the source
            // of truth, so the card shows where the account stands and the
            // server credits the payment when it can read the settlement.
            keep(await api.status())
            return
          }
          await new Promise(resolve => setTimeout(resolve, 1_500))
        }
      }
    } catch (error) {
      if (reader === account) failure.value = apiErrorMessage(error, t('subscription.loadFailure'))
    } finally {
      if (reader === account) loading.value = false
    }
  }

  /** Reads once per page, however many places ask on the same tick. */
  async function load(): Promise<void> {
    if (!inflight) {
      const reader = account
      const request = (async () => {
        await read()
        if (reader === account) await readAllowance()
      })().finally(() => {
        if (inflight === request) inflight = null
      })
      inflight = request
    }
    await inflight
  }

  /**
   * One invoice for the picked currency, then the payment sheet, which the
   * shops page opens over itself rather than handing the seller to the
   * checkout page. A subscription is a two-tap purchase; sending someone to a
   * full checkout and leaving them there after they pay is more page than the
   * purchase deserves.
   */
  async function pay(currency: SupportedCurrency): Promise<void> {
    if (paying.value || checkout.value) return
    const payer = account
    paying.value = currency
    failure.value = ''
    try {
      const invoice = await api.startPayment(currency)
      if (payer !== account) return
      api.rememberPending(invoice.payment_id)
      checkout.value = { source: invoice.payload, currency }
    } catch (error) {
      if (payer === account) failure.value = apiErrorMessage(error, t('subscription.payFailure'))
    } finally {
      if (payer === account) paying.value = ''
    }
  }

  /** The sheet was closed without a payment: nothing was charged. */
  function close(): void {
    checkout.value = null
  }

  /**
   * The invoice settled in the sheet. Closing first puts the seller back on the
   * shops page, and the read that follows is what records the paid period:
   * `load` confirms the pending invoice with the same retries a buyer gets on
   * the way back to the page, so the card can say how long is left by the time
   * the dialog is gone.
   */
  async function complete(): Promise<void> {
    checkout.value = null
    await load()
  }

  return {
    status,
    loading,
    failure,
    paying,
    quotes,
    covered,
    active,
    expired,
    inGrace,
    shopAccess,
    checkout,
    priceLabel,
    load,
    pay,
    close,
    complete
  }
}
