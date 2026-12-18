import type { SolanaClient } from '@vue-solana/nuxt'
import { address, type Address } from '@vue-solana/nuxt/kit'
import { computed, ref, type Ref } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { BudgetPageState } from './useBudgetPageState'
import type { useBudgetMessages } from './useBudgetMessages'
import type { useBudget } from './useBudget'
import { useBudgetApply } from './useBudgetApply'
import { confirmSignature, signAndSendOurselves } from './budgetTransactions'
import { ensureSessionSigner } from './useSessionKey'

vi.mock('./useSessionKey', () => ({
  ensureSessionSigner: vi.fn(async () => ({ address: '7Ytt1gCkR5NuMVV6sHYrC3Wt8UwdgVspZGJXjLcU4Vqy' }))
}))

vi.mock('./budgetTransactions', () => {
  const confirmSignature = vi.fn(async (_client: unknown, signature: string) => signature)
  return {
    confirmSignature,
    // The real helpers, reduced to what these tests watch: the settle or the
    // wallet send, then the confirmation.
    settlePrepared: vi.fn(async (client: unknown, _relayer: string, settle: () => Promise<string>) =>
      confirmSignature(client, await settle())
    ),
    signAndSendOurselves: vi.fn(async (
      client: unknown,
      sign: (wires: unknown[]) => Promise<unknown[]>,
      wire: unknown
    ) => {
      await sign([wire])
      return confirmSignature(client, 'wallet-signature')
    })
  }
})

vi.mock('./usePaymentProgram', async (importOriginal) => {
  const actual = await importOriginal<typeof import('./usePaymentProgram')>()
  const instruction = () => ({
    programAddress: address('11111111111111111111111111111111'),
    accounts: [],
    data: new Uint8Array()
  })
  return {
    ...actual,
    base64WireTransaction: vi.fn(() => 'signed-wire'),
    buildInstruction: vi.fn(instruction),
    buildMemoInstruction: vi.fn(instruction),
    compileWireTransaction: vi.fn(async () => new Uint8Array()),
    computeUnitLimitInstruction: vi.fn(instruction),
    deriveAssociatedTokenAddress: vi.fn(async () => address('11111111111111111111111111111111')),
    deriveConfigPda: vi.fn(async () => address('11111111111111111111111111111111')),
    preparedInstructionsMatch: vi.fn(() => true),
    wireFromBase64: vi.fn(() => new Uint8Array([1, 2, 3]))
  }
})

function deferred<T>() {
  let resolve!: (value: T | PromiseLike<T>) => void
  const promise = new Promise<T>((done) => {
    resolve = done
  })
  return { promise, resolve }
}

const buyer = address('B8V5fS6rPD9P9Hhw6xYJ2Kf7UEfFQHhBb4HfCxRxJJPb')
const relayer = 'Evmo7znLU9hSZr9t2VrGVLaqV7bifxG7RKPSGvM3Tvqw'

const sponsorPrepareBudget = vi.fn(async () => ({ transaction: 'AQ==' }))
const sponsorSettleBudget = vi.fn(async () => ({ signature: 'sponsored-signature' }))
const getSponsor = vi.fn(async () => ({
  available: true,
  open_available: true,
  address: relayer
}))
const signTransactions = vi.fn(async (transactions: unknown[]) =>
  transactions.map(() => new Uint8Array([1, 2, 3]))
)
const refresh = vi.fn(async () => {})
const recordFailure = vi.fn()
const resetMessages = vi.fn()

function setup(sessionKey?: Ref<Address | null>) {
  const state: BudgetPageState = {
    cluster: 'devnet',
    currencies: ['sol', 'usdc', 'eurc'],
    activeCurrency: ref('sol'),
    limitAmount: ref('0.1'),
    busy: ref(false),
    failure: ref(''),
    failureTitle: ref('failure-title'),
    success: ref(''),
    budget: ref(null),
    budgetPot: ref(0),
    tokenBudgets: ref({}),
    deviceKeyAddress: ref(null),
    recoverableFloat: ref(0),
    sweeping: ref(false),
    budgetsRead: ref(true)
  }
  const client = {
    rpc: {
      getBalance: vi.fn(() => ({
        send: async () => ({ value: 10_000_000_000 })
      }))
    }
  } as unknown as SolanaClient
  const budgetApi = {
    openBudgetCost: vi.fn(async () => ({
      total: 1000,
      fee: 500,
      topUp: 300,
      feeFloat: 0,
      rent: 200
    })),
    preflight: vi.fn()
  } as unknown as ReturnType<typeof useBudget>
  const messages = {
    recordFailure,
    resetMessages
  } as unknown as ReturnType<typeof useBudgetMessages>

  vi.stubGlobal('useI18n', () => ({ t: (key: string) => key }))
  vi.stubGlobal('useRuntimeConfig', () => ({ public: { cluster: 'devnet' } }))
  vi.stubGlobal('useSolanaSignTransactions', () => ({ execute: signTransactions }))
  vi.stubGlobal('usePaymentApi', () => ({
    getSponsor,
    sponsorPrepareBudget,
    sponsorSettleBudget
  }))
  vi.stubGlobal('appT', (key: string) => key)

  const { saveLimit } = useBudgetApply({
    state,
    messages,
    budgetApi,
    client,
    publicKey: ref(buyer),
    activeMint: computed(() => null),
    tokenBudget: computed(() => null),
    view: computed(() => null),
    refresh,
    amountLabel: (amount: number) => `${amount}`,
    toBaseUnits: (amount: number) => Math.round(amount * 1e9),
    unitLabel: computed(() => 'SOL'),
    sessionKey
  })
  return { state, saveLimit, budgetApi }
}

describe('sponsored allowance open', () => {
  beforeEach(() => {
    vi.clearAllMocks()
    vi.mocked(confirmSignature).mockImplementation(async (_client, signature) => signature)
  })

  afterEach(() => {
    vi.unstubAllGlobals()
  })

  it('waits for the open transaction to confirm before refreshing', async () => {
    const confirmationStarted = deferred<string>()
    let releaseConfirmation!: () => void
    const confirmationGate = new Promise<void>((resolve) => {
      releaseConfirmation = resolve
    })
    vi.mocked(confirmSignature).mockImplementation(async (_client, signature) => {
      confirmationStarted.resolve(signature)
      await confirmationGate
      return signature
    })

    const { state, saveLimit } = setup()
    const saving = saveLimit()

    await expect(confirmationStarted.promise).resolves.toBe('sponsored-signature')
    expect(sponsorPrepareBudget).toHaveBeenCalledTimes(1)
    expect(sponsorSettleBudget).toHaveBeenCalledTimes(1)
    expect(confirmSignature).toHaveBeenCalledWith(expect.anything(), 'sponsored-signature')
    expect(refresh).not.toHaveBeenCalled()
    expect(recordFailure).not.toHaveBeenCalled()

    releaseConfirmation()
    await saving

    expect(refresh).toHaveBeenCalledTimes(1)
    expect(state.success.value).toBe('budget.success.enabled')
    expect(recordFailure).not.toHaveBeenCalled()
  })

  it('has the wallet only sign when it pays its own fee, and sends the bytes itself', async () => {
    // Over the sponsored cap: the wallet pays. A wallet allowed to send changes
    // the transaction first (Phantom then fails its own simulation), so it is
    // asked to sign what was built and simulated here, and nothing more.
    getSponsor.mockResolvedValueOnce({ available: true, open_available: false, address: relayer })

    const { state, saveLimit } = setup()
    await saveLimit()

    expect(sponsorPrepareBudget).not.toHaveBeenCalled()
    expect(signAndSendOurselves).toHaveBeenCalledTimes(1)
    expect(vi.mocked(signAndSendOurselves).mock.calls[0]![1]).toBe(signTransactions)
    expect(signTransactions).toHaveBeenCalledTimes(1)
    expect(confirmSignature).toHaveBeenCalledWith(expect.anything(), 'wallet-signature')
    expect(recordFailure).not.toHaveBeenCalled()
    expect(state.success.value).toBe('budget.success.enabled')
  })
})

/**
 * Plan 0030: the wallet's own browser signs the installed app's allowance for
 * the app's key. It never creates or stores a key of its own.
 */
describe('an allowance for a key held elsewhere', () => {
  const appKey = address('BPFLoaderUpgradeab1e11111111111111111111111')

  beforeEach(() => {
    vi.clearAllMocks()
    vi.mocked(confirmSignature).mockImplementation(async (_client, signature) => signature)
  })

  afterEach(() => {
    vi.unstubAllGlobals()
  })

  it('names the given key everywhere and creates none here', async () => {
    const { state, saveLimit, budgetApi } = setup(ref(appKey))

    await saveLimit()

    expect(ensureSessionSigner).not.toHaveBeenCalled()
    expect(budgetApi.openBudgetCost).toHaveBeenCalledWith(buyer, expect.any(Number), appKey)
    expect(sponsorPrepareBudget).toHaveBeenCalledWith(expect.objectContaining({ session_key: appKey }))
    expect(state.success.value).toBe('budget.success.enabled')
  })

  it('refuses when the key has not arrived, and signs nothing', async () => {
    const { saveLimit } = setup(ref(null))

    await saveLimit()

    expect(recordFailure).toHaveBeenCalledOnce()
    expect(signTransactions).not.toHaveBeenCalled()
    expect(ensureSessionSigner).not.toHaveBeenCalled()
  })
})
