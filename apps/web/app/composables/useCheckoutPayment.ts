import type { SolanaClient } from '@vue-solana/nuxt'
import { address, type Address, type Instruction } from '@vue-solana/nuxt/kit'
import type { ComputedRef, Ref } from 'vue'
import type { InvoiceCosts } from '~/utils/invoiceCost'
import {
  computeUnitLimitInstruction,
  deriveAssociatedTokenAddress,
  deriveConfigPda,
  derivePaymentReceiptPda,
  deriveTreasuryPda,
  deriveTreasuryTokenAccount,
  type WireBytes
} from './usePaymentProgram'
import {
  formatPriceAmount,
  lamportsToSolExact,
  type PaymentOption,
  type PaymentQrPayload,
  type PaymentRecord
} from './usePaymentApi'
import { HOLD_TICK_MS, HOLD_TO_PAY_MS } from './checkoutVerification'
import {
  CheckoutFailure,
  checkoutFailure,
  type CheckoutFailureCode,
  type CheckoutStage
} from '~/utils/checkoutError'
import type { PaymentMethod } from '~/utils/funnel'
import { oneSignatureFee, unrentableShortfall } from '~/utils/walletBalance'

/** The price as the buyer reads it: "1 SOL", "1.50 USDC". */
function priceLabel(option: PaymentOption, amount: number): string {
  const decimals = option.currency === 'sol' ? 9 : option.decimals
  return `${formatPriceAmount(amount, decimals)} ${option.currency.toUpperCase()}`
}

/**
 * The refusal a wallet gets when the price is more than it holds. Both paths
 * pay the price from the wallet — a relayer only covers the fee and the two
 * record rents — so this is the one thing no sponsorship can make up for, and
 * the chain would refuse the settlement after the buyer had signed it.
 */
function shortOnPrice(option: PaymentOption, amount: number): CheckoutFailure {
  return new CheckoutFailure(
    'wallet_short_on_price',
    appT('errors.walletShortOnPrice', { price: priceLabel(option, amount) })
  )
}

/**
 * The refusal for a payment that would leave the wallet holding more than zero
 * and less than the rent-exempt minimum — a state the cluster rejects without
 * saying which number it objected to, so the page says both.
 *
 * `null` when the balance is fine, and when the cluster could not say what the
 * minimum is: unknown is not unsafe, and a check that cannot judge must not
 * refuse a payment the chain would take.
 */
function unrentableRefusal(
  held: number,
  spent: number,
  minimum: number | null
): CheckoutFailure | null {
  if (minimum === null) return null
  const shortfall = unrentableShortfall(held, spent, minimum)
  if (shortfall === null) return null
  return new CheckoutFailure(
    'wallet_leaves_unrentable_balance',
    appT('errors.walletLeavesUnrentableBalance', {
      shortfall: lamportsToSolExact(shortfall),
      minimum: lamportsToSolExact(minimum)
    })
  )
}

/**
 * The buyer's balance in one token, or 0 when the account does not exist. Any
 * other failure is thrown: a cluster that did not answer is not a wallet that
 * cannot afford the price, and saying so would send the buyer to add funds
 * they already have.
 */
async function tokenBalance(
  client: SolanaClient,
  owner: Address,
  mint: Address
): Promise<number> {
  const account = await deriveAssociatedTokenAddress(owner, mint)
  const info = await client.rpc
    .getAccountInfo(account, { commitment: 'confirmed', encoding: 'base64' })
    .send()
  // No account is no balance to pay with, and the refusal names the price.
  if (!info.value) return 0
  const balance = await client.rpc
    .getTokenAccountBalance(account, { commitment: 'confirmed' })
    .send()
  return Number(balance.value.amount)
}

/**
 * What to show when a payment fails, and the code the funnel records for it.
 * Both come from `checkoutFailure`, so the message a buyer reads and the reason
 * analytics counts cannot drift apart.
 */
function failureOf(cause: unknown): { code: CheckoutFailureCode, message: string } {
  return checkoutFailure(cause, appT('errors.notSent'))
}

/**
 * Why this caller cannot pay right now, in their language: their payments are
 * paused because several relayer-paid ones failed on chain. A caller who is not
 * signed in is told signing in lifts it.
 */
export function pausedMessage(who: 'anonymous' | 'account', until?: number | null): string {
  const minutes = Math.max(1, Math.ceil(((until ?? 0) * 1000 - Date.now()) / 60_000))
  if (who === 'anonymous') return appT('checkout.pausedAnonymous', { minutes })
  return appT('checkout.pausedAccount', { minutes })
}

/** The two ways of paying: the held allowance press and the wallet's approval. */
/**
 * A wallet the page holds only for one payment, outside the connected-wallet
 * state: Android's one-visit checkout (`useMobileWalletCheckout`) authorizes,
 * signs in and signs the settle in a single Mobile Wallet Adapter session, so
 * the session's own signer is used rather than the connected wallet's.
 */
export interface PayingWallet {
  address: Address
  signTransactions: (wires: WireBytes[]) => Promise<ArrayLike<number>[]>
}

export function useCheckoutPayment(deps: {
  api: ReturnType<typeof usePaymentApi>
  budget: ReturnType<typeof useBudget>
  client: SolanaClient
  /** Starts the page's own minute of receipt reads over after a send. */
  restartChainReads: () => void
  execute: ReturnType<typeof useSolanaSignAndSendTransaction>['execute']
  signTransactions: ReturnType<typeof useSolanaSignTransactions>['execute']
  payer: () => Address | null
  payload: Ref<PaymentQrPayload | null>
  record: Ref<PaymentRecord | null>
  busy: Ref<boolean>
  signature: Ref<string | null>
  failure: Ref<string>
  settled: ComputedRef<boolean>
  canPaySilently: ComputedRef<boolean>
  canPayFromAllowance: ComputedRef<boolean>
  selected: ComputedRef<PaymentOption>
  payableAmount: ComputedRef<number>
  costs: Ref<InvoiceCosts | null>
  costsError: Ref<string>
  refreshCosts: () => Promise<InvoiceCosts | null>
  addressFor: (option: PaymentOption, amount: number) => Promise<Address>
  /** The cluster's rent-exempt minimum in lamports, or null when unknown. */
  rentMinimum: () => Promise<number | null>
  /**
   * Plan 0030: the installed iPhone app's linked wallet is the payer, with no
   * wallet connected. Only the allowance can pay for it.
   */
  standingIn?: ComputedRef<boolean>
}) {
  const {
    api, budget, client, execute, signTransactions, payer, payload, record, busy,
    signature, failure, settled, canPaySilently, canPayFromAllowance, selected,
    payableAmount, costs, costsError, refreshCosts, addressFor, restartChainReads,
    rentMinimum
  } = deps

  const funnel = useFunnel()
  /** Which way this page's last attempt chose to pay: the funnel separates them. */
  const method = ref<PaymentMethod>('wallet_relayer')
  /** How far the attempt in flight had reached, for the failure it reports. */
  let reached: CheckoutStage = 'price'
  /** The one-visit session paying the attempt in flight, if any. */
  let paying: PayingWallet | undefined

  /**
   * The relayer to hand this settlement to, or null when the wallet has to pay
   * for it itself. The endpoint answers with its key and whether it will take
   * this payment for this wallet, so the answer is the same for a buyer who
   * never signed in. A request that fails is not a failed payment, so it
   * answers null and leaves the wallet's own path in place.
   *
   * A caller who is paused — several of their relayer-paid payments failed on
   * chain — is refused here with the reason, and gets no payment at all: not
   * the relayer's, and not the self-paid fallback either.
   */
  async function relayerAddress(wallet?: string): Promise<Address | null> {
    let info: Awaited<ReturnType<typeof api.getSponsor>>
    try {
      info = await api.getSponsor(wallet)
    } catch {
      return null
    }
    if (info.paused) {
      throw new CheckoutFailure('sponsor_paused', pausedMessage(info.paused, info.paused_until))
    }
    return info.available && info.address ? address(info.address) : null
  }

  /**
   * Sends a wallet payment's settle with Payvand paying for it. This is the one
   * rule of every wallet payment, SOL or token (`docs/payment-costs.md`):
   *
   * 1. The relayer pays. The API builds the settle with the relayer as fee
   *    payer and sponsor and signs it first; this page checks it is exactly
   *    `settleFor(relayer)` before the wallet sees it; the wallet signs a
   *    transaction complete except for its own signature — so it can simulate
   *    it and preview the price — and the API sends it. The program refunds the
   *    relayer and charges the seller in that same transaction.
   * 2. Only when no relayer will pay (none configured, or a daily cap reached)
   *    does the wallet pay its own way, as its own sponsor. The program refunds
   *    it both rents and its signature in the same instruction, and the
   *    compute-unit limit keeps the wallet from adding a priority price nothing
   *    refunds, so the buyer still spends exactly the price. It only needs the
   *    lamports to front that for a moment; without them the refusal comes
   *    before a signature.
   *
   * The wallet is never the fee payer while a relayer is available: that would
   * have the buyer front what the platform pays.
   */
  async function settleThroughRelayer(input: {
    payerAddress: Address
    /** The wallet's lamports when already read (SOL path), or null. */
    held: number | null
    quote: InvoiceCosts
    /** Empty for a SOL invoice. */
    mint: string
    amount: number
    memo: string
    seller: Address
    reference: Address
    settleFor: (sponsor: Address) => Promise<Instruction>
  }): Promise<string> {
    const current = payload.value!
    const relayer = await relayerAddress(input.payerAddress)
    if (relayer) {
      const fields = {
        buyer: input.payerAddress,
        seller: input.seller,
        reference: input.reference,
        mint: input.mint,
        amount: input.amount,
        memo: input.memo,
        cluster: current.cluster,
        endpoint: current.endpoint
      }
      const instruction = await input.settleFor(relayer)
      reached = 'prepare'
      const prepared = await api.sponsorPrepare(fields)
      funnel.capture('checkout_prepared', {
        currency: selected.value.currency,
        method: 'wallet_relayer'
      })
      const wire = wireFromBase64(prepared.transaction)
      // The bytes the buyer signs came from a server: they have to be this
      // invoice's settle and nothing else before any wallet prompt opens.
      if (!preparedSettleMatches(wire, relayer, instruction)) {
        throw new CheckoutFailure('prepared_mismatch', appT('errors.preparedMismatch'))
      }
      reached = 'sign'
      const [signed] = paying
        ? await paying.signTransactions([wire])
        : await signTransactions([wire])
      funnel.capture('checkout_wallet_signed', {
        currency: selected.value.currency,
        method: 'wallet_relayer'
      })
      reached = 'send'
      method.value = 'wallet_relayer'
      return (await api.sponsorSettle({
        ...fields,
        transaction: base64WireTransaction(signed!)
      })).signature
    }

    // No relayer: the wallet fronts the rents and its one signature for the
    // length of the transaction. `sponsorshipFee` is quoted for the relayer's
    // two signatures, so it covers the wallet's one with room to spare.
    const advances = input.quote.invoiceRent + input.quote.receiptRent + input.quote.sponsorshipFee
    const extra = input.mint ? 0 : input.amount
    const needed = extra + advances
    const held = input.held ?? Number(
      (await client.rpc.getBalance(input.payerAddress, { commitment: 'confirmed' }).send()).value
    )
    if (held < needed) {
      throw new CheckoutFailure('payment_needs_sol', appT('errors.paymentNeedsSol', {
        lamports: needed,
        sol: lamportsToSolExact(needed)
      }))
    }
    // The wallet fronts both rents and its signature, and the program returns
    // all three inside the same instruction, so what it is out of pocket for is
    // the price plus that one fee — not the peak. What is left must be zero or
    // rent-exempt; anywhere in between is a settle the cluster refuses.
    const refusal = unrentableRefusal(
      held,
      extra + oneSignatureFee(input.quote.sponsorshipFee),
      await rentMinimum()
    )
    if (refusal) throw refusal
    const wire = await compileWireTransaction({
      instruction: [computeUnitLimitInstruction(), await input.settleFor(input.payerAddress)],
      payer: input.payerAddress,
      rpc: client.rpc
    })
    funnel.capture('checkout_self_paid', { currency: selected.value.currency })
    reached = 'send'
    method.value = 'self_paid'
    if (paying) {
      // The session signs and the page sends: the connected-wallet sender is
      // not this wallet. The receipt reads that follow confirm it.
      const [signed] = await paying.signTransactions([wire])
      return await client.rpc
        .sendTransaction(base64WireTransaction(signed!) as Parameters<typeof client.rpc.sendTransaction>[0], {
          encoding: 'base64',
          preflightCommitment: 'confirmed'
        })
        .send()
    }
    return await execute(wire, {
      confirm: true,
      confirmation: { commitment: 'confirmed', timeoutMs: 120_000 }
    })
  }

  /** 0..1 while the allowance button is held, 0 when it is not. */
  const holdProgress = ref(0)
  const holding = ref(false)
  let holdTimer: ReturnType<typeof setInterval> | undefined

  /**
   * Releases the allowance button: the hold is abandoned and nothing is sent.
   * Safe to call when no hold is running, which is what every cancel path does.
   */
  function stopHold() {
    if (holdTimer) clearInterval(holdTimer)
    holdTimer = undefined
    holding.value = false
    holdProgress.value = 0
  }

  /**
   * Starts the allowance's deliberate press. `stopHold` ends it — the button
   * does that when the pointer is released or the capture is lost, so a finger
   * that drifts a little is still the same press — and so does tabbing away or
   * the budget going out of reach. Only a press held for the whole count pays.
   */
  function beginHold() {
    // A press already under way keeps its own clock. A held space bar repeats
    // keydown, and a second finger is not a new press; either would restart the
    // count and the hold could never finish.
    if (holding.value || !canPayFromAllowance.value) return
    holding.value = true
    const startedAt = Date.now()
    holdTimer = setInterval(() => {
      // The press belongs to the allowance: if this browser can no longer pay
      // from it, or can no longer pay this invoice at all, the count is over.
      if (!canPayFromAllowance.value) {
        stopHold()
        return
      }
      const elapsed = Date.now() - startedAt
      holdProgress.value = Math.min(1, elapsed / HOLD_TO_PAY_MS)
      if (elapsed >= HOLD_TO_PAY_MS) void pay(true)
    }, HOLD_TICK_MS)
  }

  /**
   * Sends the invoice. A wallet payment is the buyer's tap, but a payment from
   * the monthly allowance is signed by this device's session key with no prompt
   * at all, so it runs only when the button's hold completed: `fromHold` is
   * that confirmation, and nothing else may claim it.
   */
  /**
   * Pays the invoice. `session` is a wallet held for this payment only (see
   * `PayingWallet`); without it, the connected wallet pays.
   */
  async function pay(fromHold?: true, session?: PayingWallet) {
    const current = payload.value
    const payerAddress = session?.address ?? payer()
    // A payment attempt always ends the press. If this one turns out to be a
    // no-op, the interval must not call it again on every tick.
    stopHold()
    // A send of this page's own, or a payment the chain already holds, is
    // enough: a second attempt is rejected on chain, so nothing is built for it.
    if (!current || !payerAddress || busy.value || signature.value || settled.value) return
    // Read once: this browser's session key signs without a prompt, so only a
    // completed hold may ask for that. Reading it again after the awaits below
    // would let a budget that appears mid-flight turn a tap into a silent send.
    // A one-visit session is a wallet approval by definition, never the
    // allowance's silent key.
    const fromAllowance = !session && canPaySilently.value
    if (fromAllowance && !fromHold) return
    // A stand-in has nothing to sign a wallet payment with. When its allowance
    // went out of reach between the hold and this send, stop here rather than
    // fall through to a wallet payment that can only fail.
    if (!fromAllowance && !session && deps.standingIn?.value) return

    failure.value = ''
    busy.value = true
    paying = session
    // The funnel's per-attempt state starts over with the attempt: a second
    // press on the same page must not report the first one's stage or method.
    reached = 'price'
    method.value = 'wallet_relayer'
    try {
      const seller = address(current.seller)
      const reference = address(current.reference)
      // Full price unless a code was applied. `load()` already proved the code
      // matches its details; here the amount only derives the address that gets
      // paid, so what is paid is exactly what was shown.
      const option = selected.value
      const amount = payableAmount.value
      const memo = current.memo || ''

      // Preflight against the numbers the program will use: a policy the client
      // could not read is not a reason to guess, and both checks below are
      // rejected on chain — after the buyer had signed. The first also disables
      // the button, so this is what guards every other caller; the test beside
      // this file fails if either goes away.
      const quote = costs.value ?? await refreshCosts()
      if (!quote) {
        throw new CheckoutFailure(
          'config_unavailable',
          costsError.value || appT('errors.feeConfigUnavailable')
        )
      }
      if (quote.treasuryTokenAccountMissing) {
        throw new CheckoutFailure('treasury_missing', appT('errors.treasuryTokenAccountMissing'))
      }
      if (amount < quote.minPayable) {
        throw new CheckoutFailure('invoice_too_small', appT('errors.invoiceTooSmall'))
      }

      const payment = await addressFor(option, amount)

      let sent: string
      if (option.currency === 'sol') {
        if (fromAllowance) {
          sent = await budget.sendSilentPayment(payerAddress, {
            payment,
            seller,
            reference,
            amount,
            memo
          })
          funnel.capture('checkout_allowance_paid', { currency: selected.value.currency })
          method.value = 'allowance'
        } else {
          // The relayer pays the fee and fronts the two records, never the
          // price: a wallet that does not hold the price cannot pay this
          // invoice at all, whatever it sends. Saying so before the wallet
          // opens is what keeps it from signing a transaction the chain refuses.
          const held = Number(
            (await client.rpc.getBalance(payerAddress, { commitment: 'confirmed' }).send()).value
          )
          if (held < amount) throw shortOnPrice(option, amount)
          // A relayer covers the fee and both rents, so the price is all this
          // wallet spends. Its remaining balance has to be zero or rent-exempt:
          // the cluster refuses a dust balance only after the buyer has signed.
          const refusal = unrentableRefusal(held, amount, await rentMinimum())
          if (refusal) throw refusal

          sent = await settleThroughRelayer({
            payerAddress,
            held,
            quote,
            mint: '',
            amount,
            memo,
            seller,
            reference,
            settleFor: async sponsor => buildInstruction(
              'settle_payment',
              { amount, memo },
              {
                payer: payerAddress,
                payment,
                seller,
                receipt: await derivePaymentReceiptPda(payment),
                reference,
                config: await deriveConfigPda(),
                treasury: await deriveTreasuryPda(),
                sponsor
              }
            )
          })
        }
      } else {
        const mint = address(option.mint)
        if (fromAllowance) {
          // This payment's two records come out of the session float, which the
          // program refunds in the same transaction, so the key spends only its
          // signature. One approval refills whatever gap is left before the
          // advance, and the payment follows it without a second prompt.
          const refill = await budget.tokenFloatTopUpInstructions(payerAddress, mint)
          if (refill.length > 0) {
            const wire = await compileWireTransaction({ instruction: refill, payer: payerAddress, rpc: client.rpc })
            await execute(wire, {
              confirm: true,
              confirmation: { commitment: 'confirmed', timeoutMs: 120_000 }
            })
          }
          sent = await budget.sendSilentTokenPayment(payerAddress, {
            payment,
            seller,
            reference,
            mint,
            amount,
            memo
          })
          funnel.capture('checkout_allowance_paid', { currency: selected.value.currency })
          method.value = 'allowance'
        } else {
          // The price is in the token, so the wallet has to hold it whoever
          // pays the fee: an account with less than the price can only end in a
          // signature the chain refuses.
          const heldTokens = await tokenBalance(client, payerAddress, mint).catch(() => {
            throw new CheckoutFailure('balance_unreadable', appT('errors.balanceUnreadable'))
          })
          if (heldTokens < amount) throw shortOnPrice(option, amount)

          // The fee leaves the buyer's account for the treasury's own token
          // account and the treasury refunds the record rents in SOL, so the
          // price is all the buyer spends. The seller's account is theirs to
          // have opened.
          sent = await settleThroughRelayer({
            payerAddress,
            held: null,
            quote,
            mint,
            amount,
            memo,
            seller,
            reference,
            settleFor: async sponsor => buildInstruction(
              'settle_token_payment',
              { amount, memo },
              {
                payer: payerAddress,
                payment,
                seller,
                seller_token_account: await deriveAssociatedTokenAddress(seller, mint),
                payer_token_account: await deriveAssociatedTokenAddress(payerAddress, mint),
                mint,
                receipt: await derivePaymentReceiptPda(payment),
                reference,
                config: await deriveConfigPda(),
                treasury: await deriveTreasuryPda(),
                treasury_token_account: await deriveTreasuryTokenAccount(mint),
                // The key that pays the network fee and advances both record
                // rents, and gets the treasury's refund of them.
                sponsor
              }
            )
          })
        }
      }
      signature.value = sent
      // The send is the other moment the chain leads the API: a fresh minute of
      // the page's own receipt reads starts here, even on a page that has been
      // open longer than one.
      restartChainReads()

      record.value = await api.getPayment(payment, {
        cluster: current.cluster,
        endpoint: current.endpoint
      })
    } catch (cause) {
      const failed = failureOf(cause)
      failure.value = failed.message
      funnel.capture('checkout_failed', { stage: reached, reason: failed.code })
    } finally {
      busy.value = false
      paying = undefined
    }
  }

  return { holding, holdProgress, beginHold, stopHold, pay, method }
}
