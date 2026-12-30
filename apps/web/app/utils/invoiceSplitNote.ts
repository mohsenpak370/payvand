import {
  MAX_SOL_FEE_LAMPORTS,
  MAX_TOKEN_FEE_BASE_UNITS,
  type InvoiceCosts
} from './invoiceCost'
import { currencySymbol, formatTokenAmountExact, lamportsToSolExact } from '~/composables/usePaymentApi'

/**
 * The text and numbers behind `InvoiceSplitNote`, kept out of the component so
 * the wording choice can be tested against the fee math it describes.
 */
type SplitCurrency = InvoiceCosts['currency']

/** An amount in the invoice's currency, exact and with its symbol. */
function splitMoney(amount: number, currency: SplitCurrency): string {
  return currency === 'sol'
    ? `${lamportsToSolExact(amount)} SOL`
    : `${formatTokenAmountExact(amount, 6)} ${currencySymbol(currency)}`
}

export interface SplitLabels {
  net: string
  fee: string
  record: string
  max: string
}

/**
 * The numbers the tooltip prints. `fee` is the seller's total deduction: on SOL
 * that is the program's fee plus the marker's rent, which the split pays beside
 * it. `record` is what the payment costs inside that deduction: the marker's
 * rent and the network fee on SOL, the flat plus the network fee on tokens.
 */
export function splitLabels(costs: InvoiceCosts | null): SplitLabels {
  if (!costs) return { net: '', fee: '', record: '', max: '' }
  const markerRent = costs.currency === 'sol' ? costs.receiptRent : 0
  const totalFee = costs.fee + markerRent
  const costsInside = costs.currency === 'sol'
    ? Math.min(totalFee, costs.receiptRent + costs.networkFee)
    : costs.recordFee
  const ceiling = costs.currency === 'sol' ? MAX_SOL_FEE_LAMPORTS : MAX_TOKEN_FEE_BASE_UNITS
  return {
    net: splitMoney(costs.sellerReceives, costs.currency),
    fee: splitMoney(totalFee, costs.currency),
    record: splitMoney(costsInside, costs.currency),
    max: splitMoney(ceiling + markerRent, costs.currency)
  }
}

export interface FeeNote {
  /** Locale key; the `Key` suffix lets the i18n key audit see the literal. */
  lineKey: string
  params: Record<string, string | number>
}

/**
 * The tooltip's first line, for a price that can settle: the sell form shows the
 * minimum instead of this note below it. Under the floor there is no protocol
 * fee, so it is the record rent and network fee alone; at the cap, the ceiling and the band rate that would have
 * applied; otherwise the fee with its effective percentage of the whole price.
 * Both percentages are rounded to two decimals.
 */
export function feeNote(costs: InvoiceCosts): FeeNote {
  const labels = splitLabels(costs)
  if (costs.feeIsFloor) {
    return { lineKey: 'invoiceSplit.costsLine', params: { fee: labels.record } }
  }
  if (costs.feeIsCapped) {
    const ratePercent = shortPercent(costs.feeBps / 100)
    return {
      lineKey: 'invoiceSplit.feeCapLine',
      params: { percent: ratePercent, fee: labels.fee, max: labels.max }
    }
  }
  return {
    lineKey: 'invoiceSplit.feeLine',
    params: { percent: shortPercent(costs.feePercent), fee: labels.fee }
  }
}

/** Two decimals at most, and no trailing zeros: `1`, `0.5`, `0.89`. */
function shortPercent(percent: number): string {
  return String(Number(percent.toFixed(2)))
}
