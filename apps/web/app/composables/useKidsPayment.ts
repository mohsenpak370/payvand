import { address, type Address } from '@vue-solana/nuxt/kit'
import type { KidsCurrency } from '#shared/kids'
import type { PaymentRecord, SponsorInfo, SponsoredPrepared } from './usePaymentApi'
import {
  base64WireTransaction,
  deriveAssociatedTokenAddress,
  mintForCurrency,
  wireFromBase64
} from './usePaymentProgram'
import { tokenSettleInstruction } from './tokenSettle'
import { createKidsInvoice, readKidsInvoice, type KidsInvoice } from '~/utils/kidsInvoice'
import type { KidsWallet } from '~/utils/kidsWallet'

/** Why a practice step stopped; each one has its own `kids.errors.*` sentence. */
export type KidsRefusalCode
  = | 'notOurCode'
    | 'otherCoin'
    | 'notEnough'
    | 'alreadyPaid'
    | 'needMoneyFirst'
    | 'tooSmall'
    | 'later'
    | 'slow'

export class KidsRefusal extends Error {
  constructor(readonly code: KidsRefusalCode) {
    super(code)
    this.name = 'KidsRefusal'
  }
}

/** The sentence for anything a practice step can throw. */
export function kidsRefusalCode(cause: unknown): KidsRefusalCode {
  return cause instanceof KidsRefusal ? cause.code : 'later'
}

const PAID_POLL_MS = 3_000
/** How long the payer's screen waits for the chain before it says so. */
const PAID_WAIT_MS = 60_000

/**
 * Asking for and paying test money, over the routes every payment uses
 * (`docs/payment-costs.md`, "Kids practice payments"). The relayer always pays the
 * costs: a kids wallet holds no SOL, so there is no self-paid way around it. No
 * request carries a session token, even when an adult is signed in here.
 */
export function useKidsPayment() {
  const { client } = useSolanaClient()
  const { apiBase, cluster } = useRuntimeConfig().public
  const { estimateInvoiceCosts } = useInvoiceCosts()

  const mintOf = (currency: KidsCurrency) => mintForCurrency(currency, cluster)!

  /** The coins held, or null when the wallet never held this coin at all. */
  async function balance(owner: Address, currency: KidsCurrency): Promise<number | null> {
    const account = await deriveAssociatedTokenAddress(owner, mintOf(currency))
    const info = await client.rpc
      .getAccountInfo(account, { commitment: 'confirmed', encoding: 'base64' })
      .send()
    if (!info.value) return null
    const held = await client.rpc.getTokenAccountBalance(account, { commitment: 'confirmed' }).send()
    return Number(held.value.amount)
  }

  /**
   * A new code asking for `amount`. A payment only goes to a token account that
   * exists, and a kids wallet cannot pay to open one: its first coins do that.
   */
  async function ask(owner: Address, currency: KidsCurrency, amount: number): Promise<KidsInvoice> {
    if (await balance(owner, currency) === null) throw new KidsRefusal('needMoneyFirst')
    const costs = await estimateInvoiceCosts(amount, currency, { mint: mintOf(currency), cluster })
    if (amount < costs.minPayable) throw new KidsRefusal('tooSmall')
    if (costs.treasuryTokenAccountMissing) throw new KidsRefusal('later')
    return await createKidsInvoice(owner, currency, amount, cluster)
  }

  /** The code behind a scanned or opened link, if this child can pay it. */
  async function read(text: string, currency: KidsCurrency): Promise<KidsInvoice> {
    const invoice = await readKidsInvoice(text, cluster)
    if (!invoice) throw new KidsRefusal('notOurCode')
    if (invoice.currency !== currency) throw new KidsRefusal('otherCoin')
    return invoice
  }

  async function isPaid(invoice: KidsInvoice): Promise<boolean> {
    const record = await $fetch<PaymentRecord>(`${apiBase}/api/payments/${invoice.id}`, {
      params: { cluster }
    })
    return record.status === 'settled'
  }

  /** True once the chain has the payment; false when `signal` or the wait ends. */
  async function waitUntilPaid(
    invoice: KidsInvoice,
    options: { signal?: AbortSignal, waitMs?: number } = {}
  ): Promise<boolean> {
    const until = Date.now() + (options.waitMs ?? Infinity)
    while (!options.signal?.aborted) {
      // An answer that did not come is not an unpaid code; the next one may.
      if (await isPaid(invoice).catch(() => false)) return !options.signal?.aborted
      if (Date.now() >= until) return false
      await new Promise(resolve => setTimeout(resolve, PAID_POLL_MS))
    }
    return false
  }

  /** Pays `invoice` and answers once it is seen paid on chain. */
  async function pay(wallet: KidsWallet, invoice: KidsInvoice): Promise<void> {
    if (await isPaid(invoice)) throw new KidsRefusal('alreadyPaid')
    if ((await balance(wallet.address, invoice.currency) ?? 0) < invoice.amount) {
      throw new KidsRefusal('notEnough')
    }
    const sponsor = await $fetch<SponsorInfo>(`${apiBase}/api/sponsor`, {
      query: { wallet: wallet.address }
    })
    if (!sponsor.available || !sponsor.address) throw new KidsRefusal('later')
    const relayer = address(sponsor.address)
    const terms = {
      seller: invoice.seller,
      reference: invoice.reference,
      mint: mintOf(invoice.currency),
      amount: invoice.amount,
      memo: ''
    }
    const fields = { ...terms, buyer: wallet.address, cluster }
    const settle = await tokenSettleInstruction({
      ...terms,
      payer: wallet.address,
      payment: invoice.id,
      sponsor: relayer
    })
    const prepared = await $fetch<SponsoredPrepared>(`${apiBase}/api/sponsor/prepare`, {
      method: 'POST',
      body: fields
    })
    const signed = await wallet.signSettle(wireFromBase64(prepared.transaction), relayer, settle)
    let lost: unknown
    try {
      await $fetch(`${apiBase}/api/sponsor/settle`, {
        method: 'POST',
        body: { ...fields, transaction: base64WireTransaction(signed) }
      })
    } catch (cause) {
      // The answer can be lost after the payment was sent, so the chain decides.
      lost = cause
    }
    const paid = await waitUntilPaid(invoice, { waitMs: lost ? PAID_POLL_MS * 2 : PAID_WAIT_MS })
    if (!paid) throw lost ?? new KidsRefusal('slow')
  }

  return { balance, ask, read, waitUntilPaid, pay }
}
