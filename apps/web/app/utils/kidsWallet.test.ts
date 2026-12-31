import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import {
  createKeyPairSignerFromPrivateKeyBytes,
  getCompiledTransactionMessageDecoder,
  getTransactionDecoder,
  type Address
} from '@vue-solana/nuxt/kit'
import { tokenSettleInstruction } from '~/composables/tokenSettle'
import {
  buildInstruction,
  compileWireTransaction,
  computeUnitLimitInstruction,
  createReference,
  mintForCurrency
} from '~/composables/usePaymentProgram'
import { fakeKeyStore } from '~/test-utils/fakeKeyStore'
import { clearKidsWallet, openKidsWallet } from './kidsWallet'

let store: ReturnType<typeof fakeKeyStore>

beforeEach(() => {
  store = fakeKeyStore()
  vi.stubGlobal('indexedDB', store.factory)
  vi.stubGlobal('buildInstruction', buildInstruction)
})
afterEach(() => vi.unstubAllGlobals())

const rpc = {
  getLatestBlockhash: () => ({
    send: async () => ({ value: { blockhash: '11111111111111111111111111111111', lastValidBlockHeight: 1n } as never })
  })
}

async function settleFor(payer: Address, amount: number, sponsor: Address) {
  return await tokenSettleInstruction({
    payer,
    payment: createReference(),
    seller: createReference(),
    reference: createReference(),
    mint: mintForCurrency('usdc', 'devnet')!,
    amount,
    memo: '',
    sponsor
  })
}

describe('the kids wallet key', () => {
  it('is made once, cannot be read out, and is the same after a reload', async () => {
    const first = await openKidsWallet()
    expect((await openKidsWallet()).address).toBe(first.address)
    const { privateKey } = store.records.get('main') as CryptoKeyPair
    expect(privateKey.extractable).toBe(false)
    await expect(crypto.subtle.exportKey('pkcs8', privateKey)).rejects.toThrow()
  })

  it('gives two tabs that start together the same wallet', async () => {
    const [one, two] = await Promise.all([openKidsWallet(), openKidsWallet()])
    expect(one.address).toBe(two.address)
  })

  it('never replaces a wallet it could not read, and fails without a store', async () => {
    const { address } = await openKidsWallet()
    store.state.broken = true
    await expect(openKidsWallet()).rejects.toThrow()
    store.state.broken = false
    expect((await openKidsWallet()).address).toBe(address)
  })

  it('is gone after leaving, and says when it could not be deleted', async () => {
    const { address } = await openKidsWallet()
    store.state.broken = true
    await expect(clearKidsWallet()).rejects.toThrow()
    store.state.broken = false
    await clearKidsWallet()
    expect(store.records.size).toBe(0)
    expect((await openKidsWallet()).address).not.toBe(address)
  })

  it('signs its own slot of the settle it built, and nothing else', async () => {
    const wallet = await openKidsWallet()
    const relayer = (await createKeyPairSignerFromPrivateKeyBytes(new Uint8Array(32).fill(7))).address
    const settle = await settleFor(wallet.address, 1_000_000, relayer)
    const wireOf = (instruction: typeof settle) => compileWireTransaction({
      instruction: [computeUnitLimitInstruction(), instruction],
      payer: relayer,
      rpc
    })
    const signed = getTransactionDecoder().decode(
      new Uint8Array(await wallet.signSettle(await wireOf(settle), relayer, settle))
    )
    expect(signed.signatures[wallet.address]).toHaveLength(64)
    expect(signed.signatures[relayer]).toBeNull()
    const message = getCompiledTransactionMessageDecoder().decode(signed.messageBytes)
    expect((message as { staticAccounts: Address[] }).staticAccounts[0]).toBe(relayer)

    const other = await settleFor(wallet.address, 9_000_000, relayer)
    await expect(wallet.signSettle(await wireOf(other), relayer, settle)).rejects.toThrow()
  })
})
