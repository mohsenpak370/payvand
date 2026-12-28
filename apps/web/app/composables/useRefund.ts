import {
  AccountRole,
  address,
  type Address,
  type Instruction
} from '@vue-solana/nuxt/kit'
import { transferLamportsInstruction } from './budgetMath'
import type { SupportedCurrency } from './usePaymentApi'
import {
  TOKEN_PROGRAM_ID,
  compileWireTransaction,
  deriveAssociatedTokenAddress,
  mintForCurrency
} from './usePaymentProgram'
import { useSellerTokenAccount } from './useSellerTokenAccount'
import { useWalletSignAndSendTransaction } from './useWalletSignTransaction'
import type { RefundResponse } from './useShop'
import type { MyTransaction } from '~/utils/transactionsPage'

/**
 * SPL Token `TransferChecked` (instruction 12), built by hand like the system
 * transfer: [12, amount u64 little-endian, decimals u8]. Accounts in the
 * program's order: source, mint, destination, owner.
 */
export function transferCheckedInstruction(
  source: Address,
  mint: Address,
  destination: Address,
  owner: Address,
  amount: number,
  decimals: number
): Instruction {
  const data = new Uint8Array(10)
  data[0] = 12
  const view = new DataView(data.buffer)
  view.setBigUint64(1, BigInt(amount), true)
  data[9] = decimals
  return {
    programAddress: TOKEN_PROGRAM_ID,
    accounts: [
      { address: source, role: AccountRole.WRITABLE },
      { address: mint, role: AccountRole.READONLY },
      { address: destination, role: AccountRole.WRITABLE },
      { address: owner, role: AccountRole.READONLY_SIGNER }
    ],
    data
  }
}

/**
 * Refunds a settled shop payment (plan 0023). The seller's linked wallet sends
 * the money straight to the wallet that paid — a system transfer for SOL, an
 * SPL token transfer between the two wallets' associated token accounts for a
 * stablecoin — and the API records it once the confirmed transfer is read on
 * chain. Payvand never holds the money and the relayer is not part of it.
 */
export function useRefund() {
  const api = useShopApi()
  const { t } = useI18n()
  // Taken here, in setup, and not in `refund`: they read the Solana plugin with
  // `inject()`, which finds nothing once a click handler is what is running.
  const { client } = useSolanaClient()
  const { execute } = useWalletSignAndSendTransaction()
  const { ensureSellerTokenAccount } = useSellerTokenAccount()
  const refunding = ref(false)
  const failure = ref('')

  /** Refunds what is still left of `item`; returns the recorded refund or null. */
  async function refund(
    item: MyTransaction,
    wallet: string,
    cluster: string
  ): Promise<RefundResponse | null> {
    failure.value = ''
    const shopId = item.shop_id
    if (!shopId) {
      failure.value = t('profile.refundFailure')
      return null
    }
    const refunded = item.refunded_amount ?? 0
    const amount = Math.max(0, item.amount - refunded)
    if (amount <= 0) {
      failure.value = t('profile.refundFailure')
      return null
    }
    refunding.value = true
    try {
      const seller = address(wallet)
      const buyer = address(item.counterparty)

      let instruction: Instruction
      if (item.currency === 'sol') {
        instruction = transferLamportsInstruction(seller, buyer, amount)
      } else {
        const mint = mintForCurrency(item.currency, cluster)
        if (!mint) throw new Error(t('profile.refundFailure'))
        // The seller's token account was opened when the shop priced in this
        // coin; this asks once and does nothing when it is already there.
        await ensureSellerTokenAccount(seller, item.currency as SupportedCurrency, cluster)
        const source = await deriveAssociatedTokenAddress(seller, mint)
        const destination = await deriveAssociatedTokenAddress(buyer, mint)
        instruction = transferCheckedInstruction(
          source,
          mint,
          destination,
          seller,
          amount,
          item.decimals
        )
      }

      const wire = await compileWireTransaction({
        instruction,
        payer: seller,
        rpc: client.rpc
      })
      const signature = await execute(wire, {
        confirm: true,
        confirmation: { commitment: 'confirmed', timeoutMs: 120_000 }
      })
      return await api.refundTransaction(shopId, {
        invoice: item.id,
        amount,
        signature
      })
    } catch (error) {
      failure.value = apiErrorMessage(error, t('profile.refundFailure'))
      return null
    } finally {
      refunding.value = false
    }
  }

  return { refund, refunding, failure }
}
