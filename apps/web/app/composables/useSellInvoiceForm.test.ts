import type { Ref } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { invoiceCosts, type FeePolicy, type InvoiceCosts } from '~/utils/invoiceCost'
import {
  lamportsToSol,
  solToLamports,
  type CreatePaymentInput,
  type DiscountCode,
  type SupportedCurrency
} from './usePaymentApi'
import { createReference } from './usePaymentProgram'
import { clearShopCache, readThroughShopCache } from '~/utils/shopCache'
import type { ShopWithProducts } from './useShop'
import { useSellInvoiceForm } from './useSellInvoiceForm'

/**
 * The seller's net comes from `estimateInvoiceCosts`, and that quote only
 * charges a currency's flat when it is told which mint the invoice pays in. A
 * sell form that quoted without one showed a USDC/EURC seller 89,400 base units
 * more than the program would hand them.
 */

const USDC_MINT = '4zMMC9srt5Ri5X14GAgXhaHii3GnPAEERYPJgZJDncDU'
const EURC_MINT = 'HzwqbKZw8HxMN6bF2yFZNrht3c2iXXzpKcFu7uBEDKtr'

const policy: FeePolicy = {
  feeBpsBelow: 100,
  feeBpsAbove: 50,
  solTierLamports: 100_000_000,
  tokenTierBaseUnits: 10_000_000,
  flatUsdcBaseUnits: 89_400,
  flatEurcBaseUnits: 89_400,
  usdcMint: USDC_MINT,
  eurcMint: EURC_MINT,
  feeMode: 'seller'
}

const quote = (
  amount: number,
  currency: SupportedCurrency,
  mint: string | undefined
): InvoiceCosts => invoiceCosts({
  policy,
  amount,
  currency,
  mint,
  invoiceRent: 1_000_000,
  receiptRent: 1_244_960
})

// Just enough Nuxt reactivity for a form that is only read. The cast is the
// missing `[RefSymbol]` brand: the form never subscribes, it only reads.
const ref = <T>(value: T) => ({ value }) as unknown as Ref<T>
const computed = <T>(compute: () => T) => ({
  get value(): T {
    return compute()
  }
})

let estimateInvoiceCosts: ReturnType<typeof vi.fn>
let watchers: Array<(value?: unknown) => void>

beforeEach(() => {
  estimateInvoiceCosts = vi.fn(async (amount: number, currency: SupportedCurrency) =>
    quote(
      amount,
      currency,
      currency === 'sol' ? undefined : currency === 'eurc' ? EURC_MINT : USDC_MINT
    )
  )
  watchers = []

  vi.stubGlobal('ref', ref)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('watch', (_sources: unknown, callback: (value?: unknown) => void) => {
    watchers.push(callback)
  })
  // The quote is fired from `onMounted`, so the stub runs it at construction.
  vi.stubGlobal('onMounted', (callback: () => void) => callback())
  vi.stubGlobal('useI18n', () => ({ t: (key: string) => key }))
  vi.stubGlobal('appT', (key: string) => key)
  vi.stubGlobal('usePaymentApi', () => ({ createPayment: async () => ({}) }))
  vi.stubGlobal('useShopApi', () => ({ list: async () => [] }))
  vi.stubGlobal('useSolanaWallet', () => ({ publicKey: ref(null), connected: ref(false) }))
  vi.stubGlobal('useSellerTokenAccount', () => ({ ensureSellerTokenAccount: async () => {} }))
  vi.stubGlobal('useCurrencyPreference', () => ({ currency: ref('sol') }))
  vi.stubGlobal('useInvoiceCosts', () => ({ estimateInvoiceCosts }))
  vi.stubGlobal('solToLamports', solToLamports)
  vi.stubGlobal('lamportsToSol', lamportsToSol)
  vi.stubGlobal('createReference', createReference)
})

afterEach(() => {
  vi.unstubAllGlobals()
})

/** The form in the currency it charges, optionally priced at `0.01`. */
function sellFormIn(currency: SupportedCurrency, price = '') {
  const form = useSellInvoiceForm({
    cluster: 'devnet',
    selectedDiscount: ref(null),
    allowDiscounts: ref(false),
    priceCurrency: ref(currency),
    applyCreated: () => {}
  })
  if (price) {
    form.priceInput.value = price
    watchers.forEach(callback => callback(0))
  }
  return form
}

/**
 * A discount code is offered where it can price something: only a payment built
 * from the shop's products, with products actually on the tray. A typed price,
 * or an empty cart, hides the discount sections.
 */
describe('where a discount code may be attached', () => {
  const product = {
    id: 'p1',
    shop_id: 'shop-1',
    name: 'Flat white',
    details: '',
    category: '',
    image_url: '',
    price_lamports: 5_000_000,
    variants: [
      {
        id: 'v1',
        name: 'Default',
        price_lamports: 5_000_000,
        resolved_price_lamports: 5_000_000,
        is_default: true,
        created_at_unix: 0
      }
    ],
    default_variant_id: 'v1',
    created_at_unix: 0
  }

  it('offers none on a page that is not a shop\'s', () => {
    const form = sellFormIn('sol')
    form.priceMode.value = 'products'
    form.cart.value = [{ product, variant: product.variants[0]!, quantity: 1 }]

    expect(form.shopScoped.value).toBe(false)
    expect(form.discountAllowed.value).toBe(false)
  })

  it('offers one on a shop\'s own page only while its menu fills the payment', () => {
    const form = useSellInvoiceForm({
      cluster: 'devnet',
      shopId: 'shop-1',
      selectedDiscount: ref(null),
      allowDiscounts: ref(false),
      priceCurrency: ref('sol'),
      applyCreated: () => {}
    })

    expect(form.priceMode.value).toBe('products')
    expect(form.discountAllowed.value).toBe(false)

    form.cart.value = [{ product, variant: product.variants[0]!, quantity: 1 }]
    expect(form.discountAllowed.value).toBe(true)

    form.priceMode.value = 'amount'
    expect(form.discountAllowed.value).toBe(false)
  })
})

/**
 * What the invoice lets the buyer do with the seller's codes. The flag rides
 * in the QR code, and the payment page offers the buyer nothing else, so the
 * body sent to the API is the whole of this rule.
 */
describe('the invoice that invites the buyer\'s own code', () => {
  const seller = 'So11111111111111111111111111111111111111112'
  const product = {
    id: 'p1',
    shop_id: 'shop-1',
    name: 'Flat white',
    details: '',
    category: '',
    image_url: '',
    price_lamports: 5_000_000,
    variants: [
      {
        id: 'v1',
        name: 'Default',
        price_lamports: 5_000_000,
        resolved_price_lamports: 5_000_000,
        is_default: true,
        created_at_unix: 0
      }
    ],
    default_variant_id: 'v1',
    created_at_unix: 0
  }
  const code: DiscountCode = { id: 'd1', code: 'SAVE10', percent_off: 10 }

  let created: CreatePaymentInput[]

  beforeEach(() => {
    created = []
    vi.stubGlobal('usePaymentApi', () => ({
      createPayment: async (body: CreatePaymentInput) => {
        created.push(body)
        return { payment: { items: [] }, qrPayload: '{}' }
      }
    }))
    vi.stubGlobal('useSolanaWallet', () => ({ publicKey: ref(seller), connected: ref(true) }))
  })

  /** Creates the invoice the form describes and returns what it posted. */
  async function post(options: {
    shopId?: string
    fromProducts?: boolean
    typedAmount?: boolean
    allowDiscounts?: boolean
    discount?: DiscountCode | null
  }) {
    // These are all shop payments now: a page not made for a shop prices a
    // typed amount and offers nothing from the shop feature.
    const form = useSellInvoiceForm({
      cluster: 'devnet',
      shopId: options.shopId ?? 'shop-1',
      selectedDiscount: ref(options.discount ?? null),
      allowDiscounts: ref(options.allowDiscounts ?? false),
      priceCurrency: ref('sol'),
      applyCreated: () => {}
    })
    if (options.typedAmount) {
      form.priceMode.value = 'amount'
      form.priceInput.value = '0.01'
    }
    if (options.fromProducts) {
      form.priceMode.value = 'products'
      form.cart.value = [{ product, variant: product.variants[0]!, quantity: 2 }]
    }
    await form.createPayment()
    return created[0]!
  }

  it('invites one on a payment built from products', async () => {
    const body = await post({ fromProducts: true, allowDiscounts: true })

    expect(body.allow_discounts).toBe(true)
    expect(body.items).toHaveLength(1)
  })

  it('stays silent when the seller left the switch off', async () => {
    const body = await post({ fromProducts: true })

    expect(body.allow_discounts).toBe(false)
  })

  it('never invites one beside a code the seller attached', async () => {
    const body = await post({ fromProducts: true, allowDiscounts: true, discount: code })

    expect(body.discount_code).toBe('SAVE10')
    expect(body.allow_discounts).toBe(false)
  })

  it('refuses an attached code that takes the cart below the minimum', async () => {
    const ensureSellerTokenAccount = vi.fn(async () => {})
    vi.stubGlobal('useSellerTokenAccount', () => ({ ensureSellerTokenAccount }))

    await post({ fromProducts: true, discount: { ...code, percent_off: 99 } })

    expect(created).toHaveLength(0)
    expect(ensureSellerTokenAccount).not.toHaveBeenCalled()
  })

  it('never invites one on a typed price, even on a shop\'s own page', async () => {
    const body = await post({ shopId: 'shop-1', typedAmount: true, allowDiscounts: true })

    expect(body.allow_discounts).toBe(false)
    expect(body.discount_code).toBeUndefined()
  })

  it('counts the on-chain note in bytes and the description in characters', async () => {
    const form = sellFormIn('sol', '0.01')
    form.description.value = 'گ'.repeat(300)
    form.memo.value = 'گ'.repeat(49)
    await form.createPayment()
    expect(form.failure.value).toBe('sell.memoTooLong')
    expect(created).toHaveLength(0)

    form.memo.value = 'گ'.repeat(48)
    await form.createPayment()
    expect(created).toHaveLength(1)
  })

  it('names the shop it was made on, so the shop lists the payment', async () => {
    const body = await post({ shopId: 'shop-7', fromProducts: true })

    expect(body.shop_id).toBe('shop-7')
  })
})

describe('the sell form\'s net quote', () => {
  it('quotes a USDC price with the USDC mint, so the flat is charged', () => {
    sellFormIn('usdc', '0.01')

    expect(estimateInvoiceCosts).toHaveBeenCalledWith(10_000, 'usdc', {
      mint: USDC_MINT,
      cluster: 'devnet'
    })
  })

  it('quotes a EURC price with the EURC mint', () => {
    sellFormIn('eurc', '0.01')

    expect(estimateInvoiceCosts).toHaveBeenCalledWith(10_000, 'eurc', {
      mint: EURC_MINT,
      cluster: 'devnet'
    })
  })

  it('quotes a SOL price with no mint, which pays no flat', () => {
    sellFormIn('sol', '0.01')

    expect(estimateInvoiceCosts).toHaveBeenCalledWith(10_000_000, 'sol', {
      mint: undefined,
      cluster: 'devnet'
    })
  })

  it('shows a server fee-floor refusal in the reader\'s language', async () => {
    vi.stubGlobal('useSolanaWallet', () => ({ publicKey: ref('seller'), connected: ref(true) }))
    vi.stubGlobal('usePaymentApi', () => ({
      createPayment: async () => {
        throw Object.assign(new Error('[POST] "https://api.example/api/payments": 400'), {
          name: 'FetchError',
          data: {
            error: 'Any wording at all.',
            code: 'price_too_small',
            currency: 'sol',
            minimum: 1_000_000
          }
        })
      }
    }))
    const form = sellFormIn('sol', '0.01')

    await form.createPayment()

    expect(form.failure.value).toBe('sell.priceTooSmall')
  })

  it('blocks a token price below the record floor and does not create or open an account', async () => {
    const created: CreatePaymentInput[] = []
    const ensureSellerTokenAccount = vi.fn(async () => {})
    vi.stubGlobal('usePaymentApi', () => ({
      createPayment: async (body: CreatePaymentInput) => {
        created.push(body)
        return { payment: { items: [] }, qrPayload: '{}' }
      }
    }))
    vi.stubGlobal('useSolanaWallet', () => ({ publicKey: ref('seller'), connected: ref(true) }))
    vi.stubGlobal('useSellerTokenAccount', () => ({ ensureSellerTokenAccount }))

    const form = sellFormIn('usdc', '0.00001')
    expect(estimateInvoiceCosts).toHaveBeenCalledWith(10, 'usdc', {
      mint: USDC_MINT,
      cluster: 'devnet'
    })
    await Promise.resolve()
    await Promise.resolve()

    expect(form.priceTooSmall.value).toBe('sell.priceTooSmall')
    expect(form.canCreate.value).toBe(false)
    expect(form.amountHelp.value).toBe('sell.priceTooSmall')

    await form.createPayment()
    expect(form.failure.value).toBe('sell.priceTooSmall')
    expect(created).toHaveLength(0)
    expect(ensureSellerTokenAccount).not.toHaveBeenCalled()
  })
})

/** The price of a cart is worked out on this page, so an old menu must not be charged. */
describe('a menu drawn from the last visit', () => {
  const shopAt = (price: number, soldOut = false) => ({
    id: 'shop-1',
    currency: 'usdc',
    products: [{
      id: 'p1',
      sold_out: soldOut,
      variants: [{ id: 'v1', resolved_price_lamports: price }]
    }]
  }) as unknown as ShopWithProducts

  async function openWith(fresh: Promise<ShopWithProducts>) {
    clearShopCache()
    await readThroughShopCache('shop-1', 'shop', async () => shopAt(1_000_000))
    vi.stubGlobal('useShopApi', () => ({ get: () => fresh }))
    vi.stubGlobal('useSolanaWallet', () => ({ publicKey: ref('seller'), connected: ref(true) }))
    const form = useSellInvoiceForm({
      cluster: 'devnet',
      shopId: 'shop-1',
      selectedDiscount: ref(null),
      allowDiscounts: ref(false),
      priceCurrency: ref<SupportedCurrency>('sol'),
      applyCreated: () => {}
    })
    const loaded = form.loadShop()
    const picked = form.shops.value[0]!.products[0]!
    form.cart.value = [{ product: picked, variant: picked.variants[0]!, quantity: 2 }]
    return { form, loaded }
  }

  it('cannot be charged until the fresh prices are in, and then charges those', async () => {
    let answer!: (shop: ShopWithProducts) => void
    const { form, loaded } = await openWith(new Promise((resolve) => {
      answer = resolve
    }))
    expect(form.canCreate.value).toBe(false)
    answer(shopAt(3_000_000))
    await loaded
    expect(form.cart.value[0]?.variant.resolved_price_lamports).toBe(3_000_000)
    expect(form.canCreate.value).toBe(true)
  })

  it('drops a pick that has sold out, and every pick when the read fails', async () => {
    const soldOut = await openWith(Promise.resolve(shopAt(1_000_000, true)))
    await soldOut.loaded
    expect(soldOut.form.cart.value).toEqual([])

    const failed = await openWith(Promise.reject(new Error('offline')))
    await failed.loaded
    expect(failed.form.cart.value).toEqual([])
    expect(failed.form.shops.value).toEqual([])
  })
})
