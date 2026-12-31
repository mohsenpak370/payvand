import type { Address, Instruction } from '@vue-solana/nuxt/kit'
import {
  deriveAssociatedTokenAddress,
  deriveConfigPda,
  derivePaymentReceiptPda,
  deriveTreasuryPda,
  deriveTreasuryTokenAccount
} from './usePaymentProgram'

/**
 * A token invoice's settle, with every account the program derives filled in.
 * `sponsor` is the key that pays the network fee and advances both record rents,
 * and gets the treasury's refund of them (`docs/payment-costs.md`).
 */
export async function tokenSettleInstruction(input: {
  payer: Address
  payment: Address
  seller: Address
  reference: Address
  mint: Address
  amount: number
  memo: string
  sponsor: Address
}): Promise<Instruction> {
  const { payer, payment, seller, reference, mint, amount, memo, sponsor } = input
  return buildInstruction(
    'settle_token_payment',
    { amount, memo },
    {
      payer,
      payment,
      seller,
      seller_token_account: await deriveAssociatedTokenAddress(seller, mint),
      payer_token_account: await deriveAssociatedTokenAddress(payer, mint),
      mint,
      receipt: await derivePaymentReceiptPda(payment),
      reference,
      config: await deriveConfigPda(),
      treasury: await deriveTreasuryPda(),
      treasury_token_account: await deriveTreasuryTokenAccount(mint),
      sponsor
    }
  )
}
