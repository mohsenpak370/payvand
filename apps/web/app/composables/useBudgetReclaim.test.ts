import type { SolanaClient } from '@vue-solana/nuxt'
import { address } from '@vue-solana/nuxt/kit'
import { computed, ref } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { BudgetPageState } from './useBudgetPageState'
import type { useBudgetMessages } from './useBudgetMessages'
import type { useBudget } from './useBudget'
import type { SponsoredCloseFields } from './usePaymentApi'
import { useBudgetReclaim } from './useBudgetReclaim'
import { confirmSignature, signAndSendOurselves } from './budgetTransactions'

vi.mock('./useSessionKey', () => ({
  forgetSessionSigner: vi.fn()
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
    deriveAssociatedTokenAddress: vi.fn(async () => address('11111111111111111111111111111111')),
    preparedInstructionsMatch: vi.fn(() => true),
    wireFromBase64: vi.fn(() => new Uint8Array([1, 2, 3]))
  }
})

const buyer = address('B8V5fS6rPD9P9Hhw6xYJ2Kf7UEfFQHhBb4HfCxRxJJPb')
const sessionKey = address('7Ytt1gCkR5NuMVV6sHYrC3Wt8UwdgVspZGJXjLcU4Vqy')
const relayer = 'Evmo7znLU9hSZr9t2VrGVLaqV7bifxG7RKPSGvM3Tvqw'

const sponsorPrepareBudgetClose = vi.fn(async (_body: SponsoredCloseFields) => ({ transaction: 'AQ==' }))
const sponsorSettleBudgetClose = vi.fn(async () => ({ signature: 'sponsored-signature' }))
const getSponsor = vi.fn(async () => ({
  available: true,
  close_available: true,
  address: relayer
}))
const signTransactions = vi.fn(async (transactions: unknown[]) =>
  transactions.map(() => new Uint8Array([1, 2, 3]))
)
const refresh = vi.fn(async () => {})
const recordFailure = vi.fn()
const resetMessages = vi.fn()

function setup() {
  const state: BudgetPageState = {
    cluster: 'devnet',
    currencies: ['sol', 'usdc', 'eurc'],
    activeCurrency: ref('sol'),
    limitAmount: ref('0.1'),
    busy: ref(false),
    failure: ref(''),
    failureTitle: ref('failure-title'),
    success: ref(''),
    budget: ref({ sessionKey } as never),
    budgetPot: ref(0),
    tokenBudgets: ref({ usdc: { sessionKey } as never }),
    deviceKeyAddress: ref(null),
    recoverableFloat: ref(0),
    sweeping: ref(false),
    budgetsRead: ref(true)
  }
  const client = {} as SolanaClient
  const budgetApi = {
    preflight: vi.fn(),
    sweepableFloat: vi.fn(async () => 0)
  } as unknown as ReturnType<typeof useBudget>
  const messages = {
    recordFailure,
    describeFailure: (error: unknown) => error instanceof Error ? error.message : 'failed',
    resetMessages
  } as unknown as ReturnType<typeof useBudgetMessages>

  vi.stubGlobal('useI18n', () => ({ t: (key: string) => key }))
  vi.stubGlobal('useRuntimeConfig', () => ({ public: { cluster: 'devnet' } }))
  vi.stubGlobal('useSolanaSignTransactions', () => ({ execute: signTransactions }))
  vi.stubGlobal('usePaymentApi', () => ({
    getSponsor,
    sponsorPrepareBudgetClose,
    sponsorSettleBudgetClose
  }))

  refresh.mockImplementation(async () => {
    state.budget.value = null
    state.tokenBudgets.value = {}
  })

  const { closeAll } = useBudgetReclaim({
    state,
    messages,
    budgetApi,
    client,
    publicKey: ref(buyer),
    view: computed(() => null),
    openCurrencies: computed(() => ['sol', 'usdc']),
    liveSessionKeys: computed(() => []),
    refresh,
    refreshRecoverableFloat: async () => {},
    unitLabel: computed(() => 'SOL')
  })
  return { state, closeAll }
}

describe('close all allowances', () => {
  beforeEach(() => {
    vi.clearAllMocks()
    vi.mocked(confirmSignature).mockImplementation(async (_client, signature) => signature)
  })

  afterEach(() => {
    vi.unstubAllGlobals()
  })

  it('closes every open allowance in one sponsored transaction', async () => {
    const { state, closeAll } = setup()

    await closeAll()

    expect(sponsorPrepareBudgetClose).toHaveBeenCalledTimes(1)
    expect(sponsorPrepareBudgetClose.mock.calls[0]![0]).toMatchObject({
      buyer,
      mints: ['', expect.any(String)]
    })
    expect(signTransactions).toHaveBeenCalledTimes(1)
    expect(sponsorSettleBudgetClose).toHaveBeenCalledTimes(1)
    expect(confirmSignature).toHaveBeenCalledWith(expect.anything(), 'sponsored-signature')
    expect(signAndSendOurselves).not.toHaveBeenCalled()
    expect(state.success.value).toBe('budget.success.closedAll')
  })
})
