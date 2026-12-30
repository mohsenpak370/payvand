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
  tier: string
}

/**
 * The numbers the tooltip prints. `fee` is the seller's total deduction: on SOL
 * that is the program's fee plus the marker's rent, which the split pays beside
 * it. `record` is what the payment costs inside that deduction: the marker's
 * rent and the network fee on SOL, the flat plus the network fee on tokens.
 */
export function splitLabels(costs: InvoiceCosts | null): SplitLabels {
  if (!costs) return { net: '', fee: '', record: '', max: '', tier: '' }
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
    max: splitMoney(ceiling + markerRent, costs.currency),
    tier: splitMoney(costs.feeTier, costs.currency)
  }
}

/** Whether the amount crosses a boundary and pays two different rates. */
function isTiered(costs: InvoiceCosts): boolean {
  return costs.feeTier > 0
    && costs.amount > costs.feeTier
    && costs.feeBpsBelow !== costs.feeBpsAbove
}

export interface FeeNote {
  /** Locale key; the `Key` suffix lets the i18n key audit see the literal. */
  lineKey: string
  params: Record<string, string | number>
}

/**
 * One line for the tooltip: the floor first (no protocol fee), then the cap
 * (the ceiling is charged), then the rate — tiered only when the amount is
 * above the boundary and the two rates differ.
 */
export function feeNote(costs: InvoiceCosts): FeeNote {
  const labels = splitLabels(costs)
  if (costs.feeIsFloor) {
    return costs.currency === 'sol'
      ? { lineKey: 'invoiceSplit.feeNoneLine', params: { fee: labels.record } }
      : { lineKey: 'invoiceSplit.feeFloorLine', params: { fee: labels.fee } }
  }
  const tiered = isTiered(costs)
  const below = costs.feeBpsBelow / 100
  const above = costs.feeBpsAbove / 100
  if (costs.feeIsCapped) {
    return tiered
      ? {
          lineKey: 'invoiceSplit.feeTierCapLine',
          params: { below, above, tier: labels.tier, fee: labels.fee, max: labels.max }
        }
      : {
          lineKey: 'invoiceSplit.feeCapLine',
          params: { percent: costs.feeBps / 100, fee: labels.fee, max: labels.max }
        }
  }
  if (tiered) {
    return {
      lineKey: 'invoiceSplit.feeTierLine',
      params: { below, above, tier: labels.tier, fee: labels.fee }
    }
  }
  return {
    lineKey: 'invoiceSplit.feeLine',
    params: { percent: costs.feeBps / 100, fee: labels.fee }
  }
}
