<script setup lang="ts">
import { nextTick } from 'vue'
import type { Product, Shop, ShopAppearance, ShopColorMode, ShopDiscount, ShopFont, ShopLayout, ShopPattern, ShopTheme, ShopWithProducts } from '~/composables/useShop'
import { priceInCurrency } from '~/composables/useShop'
import { resolveAcceptedCurrencies } from '#shared/shop'
import { currencyDecimals } from '~/composables/usePaymentApi'
import type { SupportedCurrency } from '~/composables/usePaymentApi'
import { readStoredObject, writeStoredObject } from '~/utils/persistedJson'
import { peekShopCache, shopCacheStamp } from '~/utils/shopCache'
import type { ShopTemplate } from '~/utils/shopTheme'
import {
  activeTemplateId,
  normalizeAccent,
  resolveShopAppearance,
  SHOP_TEMPLATES,
  shopAccentStyle,
  shopFontClass,
  shopPatternClass,
  shopSurfaceStyle
} from '~/utils/shopTheme'
import { MAX_DESCRIPTION_LENGTH, MAX_SEARCH_LENGTH } from '~/utils/inputLimits'

// One shop's page: its name, its description, the currency its menu is priced
// in, and what it sells. Everything here is the seller's own menu — the shop's
// payment page reads the same catalogue and turns a cart of it into a receipt.
const props = defineProps<{ shopId: string }>()

const { t } = useI18n()
const api = useShopApi()

/** The shop's saved headings, and whether the suggestion list is showing. */
const categoryOptions = ref<string[]>([])
const categoryOpen = ref(false)
const categorySuggestions = computed(() => {
  const typed = productCategory.value.trim().toLowerCase()
  return categoryOptions.value
    .filter(name => !typed || name.toLowerCase().includes(typed))
    .slice(0, 6)
})

function pickCategory(name: string): void {
  productCategory.value = name
  categoryOpen.value = false
}

const shopName = ref('')
const discountCodes = ref<ShopDiscount[]>([])
const discountsFailure = ref('')
const discountModalOpen = ref(false)
const discountCode = ref('')
const discountKind = ref<'percent' | 'fixed'>('percent')
const discountPercent = ref('10')
const discountFixed = ref('')
const discountMax = ref('')
const discountPerCustomer = ref('')
const discountMaxUses = ref('')
const discountBusy = ref(false)
const discountFormFailure = ref('')
const discountKindItems = computed<{ label: string, value: 'percent' | 'fixed' }[]>(() => [
  { label: t('shopEditor.discountKindPercent'), value: 'percent' },
  { label: t('shopEditor.discountKindFixed'), value: 'fixed' }
])
const shopDescription = ref('')
/** A direct https link to a picture, drawn by each customer's browser. */
const shopImage = ref('')
const products = ref<Product[]>([])

/**
 * Narrowing the catalogue: by heading, by stock, and how it is shown. The
 * heading list comes from the products themselves, so a heading no product uses
 * is not offered as a filter that can only return nothing.
 */
type StockFilter = 'all' | 'available' | 'sold_out'
type ProductView = 'list' | 'tree'
const filtersStorageKey = `payvand.shop-filters.v1.${props.shopId}`
const storedFilters = readStoredObject(filtersStorageKey)
const storedStock = storedFilters?.stock
const storedView = storedFilters?.view
const filtersOpen = ref(false)
const productQuery = ref(typeof storedFilters?.query === 'string' ? storedFilters.query : '')
const categoryFilter = ref(typeof storedFilters?.category === 'string' ? storedFilters.category : 'all')
const stockFilter = ref<StockFilter>(storedStock === 'available' || storedStock === 'sold_out' ? storedStock : 'all')
const viewMode = ref<ProductView>(storedView === 'tree' ? 'tree' : 'list')
watch([productQuery, categoryFilter, stockFilter, viewMode], () => {
  writeStoredObject(filtersStorageKey, {
    query: productQuery.value,
    category: categoryFilter.value,
    stock: stockFilter.value,
    view: viewMode.value
  })
})

const productCategories = computed(() => {
  const counts = new Map<string, number>()
  for (const product of products.value) {
    if (product.category) counts.set(product.category, (counts.get(product.category) ?? 0) + 1)
  }
  return [...counts.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([name, count]) => ({ name, count }))
})

/** Every heading the shop has: those in use, and those added with no product yet. */
const managedCategories = computed(() => {
  const counts = new Map(productCategories.value.map(({ name, count }) => [name, count]))
  const names = new Set([...categoryOptions.value, ...counts.keys()])
  return [...names]
    .sort((a, b) => a.localeCompare(b))
    .map(name => ({ name, count: counts.get(name) ?? 0 }))
})

const categoryFilterItems = computed(() => {
  const items: { label: string, value: string }[] = [
    { label: t('shopEditor.allCategories'), value: 'all' },
    ...productCategories.value.map(({ name }) => ({ label: name, value: name }))
  ]
  if (products.value.some(product => !product.category)) {
    items.push({ label: t('shopEditor.noCategory'), value: 'none' })
  }
  return items
})

const stockItems = computed<{ label: string, value: StockFilter }[]>(() => [
  { label: t('shopEditor.allProducts'), value: 'all' },
  { label: t('shopEditor.inStock'), value: 'available' },
  { label: t('common.soldOut'), value: 'sold_out' }
])

const viewItems = computed<{ label: string, value: ProductView }[]>(() => [
  { label: t('shopEditor.viewList'), value: 'list' },
  { label: t('shopEditor.viewTree'), value: 'tree' }
])

const filtersActive = computed(() =>
  categoryFilter.value !== 'all' || stockFilter.value !== 'all' || viewMode.value === 'tree'
)

function resetFilters() {
  categoryFilter.value = 'all'
  stockFilter.value = 'all'
  viewMode.value = 'list'
}

/** Anything narrowing the list, so the clear button shows beside the search. */
const productsNarrowing = computed(() =>
  Boolean(productQuery.value.trim())
  || categoryFilter.value !== 'all'
  || stockFilter.value !== 'all'
)

function clearProductFilters() {
  productQuery.value = ''
  categoryFilter.value = 'all'
  stockFilter.value = 'all'
}

// Removing the last product in a heading, or editing its heading away, takes
// that heading out of the list; a filter still pointing at it would show an
// empty catalogue.
watch(categoryFilterItems, (items) => {
  if (!items.some(item => item.value === categoryFilter.value)) {
    categoryFilter.value = 'all'
  }
})

const filteredProducts = computed(() => {
  const needle = productQuery.value.trim().toLowerCase()
  return products.value.filter((product) => {
    if (stockFilter.value === 'available' && product.sold_out) return false
    if (stockFilter.value === 'sold_out' && !product.sold_out) return false
    if (categoryFilter.value === 'none') {
      if (product.category) return false
    } else if (categoryFilter.value !== 'all' && product.category !== categoryFilter.value) {
      return false
    }
    if (needle && !product.name.toLowerCase().includes(needle)) return false
    return true
  })
})

/**
 * One shape for both views: the flat list is a single group with no heading,
 * the tree view one group per heading, named headings in order and the
 * uncategorised products last. The row markup lives once below it.
 */
const collapsedGroups = ref<string[]>([])
const isGroupCollapsed = (key: string) => collapsedGroups.value.includes(key)
function toggleGroup(key: string) {
  collapsedGroups.value = isGroupCollapsed(key)
    ? collapsedGroups.value.filter(item => item !== key)
    : [...collapsedGroups.value, key]
}

const productGroups = computed(() => {
  if (viewMode.value !== 'tree') {
    return [{ key: 'all', label: '', items: filteredProducts.value }]
  }
  const groups = new Map<string, Product[]>()
  for (const product of filteredProducts.value) {
    const key = product.category || ''
    const items = groups.get(key)
    if (items) items.push(product)
    else groups.set(key, [product])
  }
  const named = [...groups.entries()]
    .filter(([key]) => key !== '')
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([key, items]) => ({ key, label: key, items }))
  const uncategorized = groups.get('')
  return uncategorized
    ? [...named, { key: 'none', label: t('shopEditor.noCategory'), items: uncategorized }]
    : named
})

/**
 * The customer page's look: a ready-made template or the seller's own mix of
 * surface style, accent colour, typeface, menu layout and header pattern.
 * Saved on its own route so trying a design never touches the shop's name,
 * prices or currency.
 */
const shopTheme = ref<ShopTheme>('classic')
const shopAccent = ref('#3f65e8')
const shopFont = ref<ShopFont>('sans')
const shopLayout = ref<ShopLayout>('list')
const shopPattern = ref<ShopPattern>('none')
const shopColorMode = ref<ShopColorMode>('auto')
const savingAppearance = ref(false)
const appearanceFailure = ref('')
const appearanceSaved = ref(false)
/** The design controls live inside the details card and open on demand. */
const designOpen = ref(false)
const designSection = ref<HTMLElement | null>(null)
const accentPickerOpen = ref(false)
/** The shop fields show a read-only summary until the seller asks to edit. */
const editingDetails = ref(false)
/** The last look the API confirmed, so closing the design section can undo a try. */
const savedLook = ref<ShopAppearance>(resolveShopAppearance(null))
const savedShop = ref({
  name: '',
  description: '',
  image_url: '',
  currency: 'sol' as SupportedCurrency,
  accepted_currencies: ['sol'] as SupportedCurrency[]
})

const appearance = computed(() => resolveShopAppearance({
  theme: shopTheme.value,
  accent: shopAccent.value,
  font: shopFont.value,
  layout: shopLayout.value,
  pattern: shopPattern.value,
  color_mode: shopColorMode.value
}))
const activeTemplate = computed(() => activeTemplateId(appearance.value))

function applyLook(look: ShopAppearance): void {
  shopTheme.value = look.theme
  shopAccent.value = look.accent
  shopFont.value = look.font
  shopLayout.value = look.layout
  shopPattern.value = look.pattern
  shopColorMode.value = look.color_mode
}

async function toggleDesign(): Promise<void> {
  if (designOpen.value) {
    cancelDesign()
    return
  }
  designOpen.value = true
  appearanceFailure.value = ''
  appearanceSaved.value = false
  await nextTick()
  designSection.value?.scrollIntoView({
    behavior: 'smooth',
    block: 'start'
  })
}

function cancelDesign(): void {
  applyLook(savedLook.value)
  designOpen.value = false
  accentPickerOpen.value = false
  appearanceFailure.value = ''
}

const ACCENT_SWATCHES = ['#3f65e8', '#b45309', '#be185d', '#047857', '#1d4ed8', '#111827']

const themeItems = computed<{ label: string, value: ShopTheme }[]>(() => [
  { label: t('shopEditor.surfaceClassic'), value: 'classic' },
  { label: t('shopEditor.surfaceSoft'), value: 'soft' },
  { label: t('shopEditor.surfaceBold'), value: 'bold' }
])

const fontItems = computed<{ label: string, value: ShopFont }[]>(() => [
  { label: t('shopEditor.fontSans'), value: 'sans' },
  { label: t('shopEditor.fontSerif'), value: 'serif' },
  { label: t('shopEditor.fontMono'), value: 'mono' },
  { label: t('shopEditor.fontPoppins'), value: 'poppins' },
  { label: t('shopEditor.fontQuicksand'), value: 'quicksand' },
  { label: t('shopEditor.fontPlayfair'), value: 'playfair' },
  { label: t('shopEditor.fontLora'), value: 'lora' },
  { label: t('shopEditor.fontOswald'), value: 'oswald' }
])

const layoutItems = computed<{ label: string, value: ShopLayout }[]>(() => [
  { label: t('shopEditor.layoutList'), value: 'list' },
  { label: t('shopEditor.layoutGrid'), value: 'grid' }
])

/** Shown small and centred in the picker's tiles, not tiled across them. */
const patternThumbClass = 'shop-pattern-thumb'

const patternItems = computed<{ label: string, value: ShopPattern }[]>(() => [
  { label: t('shopEditor.patternNone'), value: 'none' },
  { label: t('shopEditor.patternFashion'), value: 'fashion' },
  { label: t('shopEditor.patternFood'), value: 'food' },
  { label: t('shopEditor.patternFastfood'), value: 'fastfood' },
  { label: t('shopEditor.patternBeauty'), value: 'beauty' },
  { label: t('shopEditor.patternGrocery'), value: 'grocery' },
  { label: t('shopEditor.patternIcecream'), value: 'icecream' },
  { label: t('shopEditor.patternCoffee'), value: 'coffee' },
  { label: t('shopEditor.patternPinstripe'), value: 'pinstripe' },
  { label: t('shopEditor.patternDots'), value: 'dots' },
  { label: t('shopEditor.patternChecker'), value: 'checker' },
  { label: t('shopEditor.patternRings'), value: 'rings' },
  { label: t('shopEditor.patternAwning'), value: 'awning' }
])

function applyTemplate(template: ShopTemplate) {
  shopTheme.value = template.theme
  shopAccent.value = template.accent
  shopFont.value = template.font
  shopLayout.value = template.layout
  appearanceSaved.value = false
}

function pickAccent(accent: unknown) {
  if (typeof accent !== 'string') return
  const next = normalizeAccent(accent)
  if (!next) return
  shopAccent.value = next
  appearanceSaved.value = false
}

function setTheme(value: unknown) {
  shopTheme.value = resolveShopAppearance({ theme: value as ShopTheme }).theme
  appearanceSaved.value = false
}

function setFont(value: unknown) {
  shopFont.value = resolveShopAppearance({ font: value as ShopFont }).font
  appearanceSaved.value = false
}

function setLayout(value: unknown) {
  shopLayout.value = resolveShopAppearance({ layout: value as ShopLayout }).layout
  appearanceSaved.value = false
}

function setPattern(value: unknown) {
  shopPattern.value = resolveShopAppearance({ pattern: value as ShopPattern }).pattern
  appearanceSaved.value = false
}

function setColorMode(value: unknown) {
  shopColorMode.value = resolveShopAppearance({ color_mode: value as ShopColorMode }).color_mode
  appearanceSaved.value = false
}

const colorModeItems = computed<{ label: string, value: ShopColorMode }[]>(() => [
  { label: t('shopEditor.colorModeAuto'), value: 'auto' },
  { label: t('shopEditor.colorModeLight'), value: 'light' },
  { label: t('shopEditor.colorModeDark'), value: 'dark' }
])

const loading = ref(true)
const savingShop = ref(false)
/** Set when the shop itself could not be opened — the page shows nothing else. */
const loadFailure = ref('')
const failure = ref('')

function applySavedShop(shop: Shop): void {
  savedShop.value = {
    name: shop.name,
    description: shop.description,
    image_url: shop.image_url,
    currency: shop.currency,
    accepted_currencies: resolveAcceptedCurrencies(shop.accepted_currencies, shop.currency)
  }
  if (!editingDetails.value) {
    shopName.value = shop.name
    shopDescription.value = shop.description
    shopImage.value = shop.image_url
  }
  shopCurrency.value = savedShop.value.currency
  savedCurrency.value = savedShop.value.currency
  acceptedCurrencies.value = [...savedShop.value.accepted_currencies]
}

function startEditDetails(): void {
  if (currencyBusy.value || acceptedBusy.value) return
  failure.value = ''
  editingDetails.value = true
}

function cancelEditDetails(): void {
  shopName.value = savedShop.value.name
  shopDescription.value = savedShop.value.description
  shopImage.value = savedShop.value.image_url
  failure.value = ''
  editingDetails.value = false
}

const { currency } = useCurrencyPreference()
const rates = useSolRates()

/**
 * What the whole menu is priced — and charged — in. A stablecoin price is its
 * own money, not a conversion of SOL, so this is shop data saved with the shop,
 * and the shop's payment page charges in it.
 */
const shopCurrency = ref<SupportedCurrency>('sol')
/** The currency the saved prices are in, which is what a change converts from. */
const savedCurrency = ref<SupportedCurrency>('sol')

const currencyOptions: { label: string, value: SupportedCurrency }[] = [
  { label: 'SOL', value: 'sol' },
  { label: 'USDC', value: 'usdc' },
  { label: 'EURC', value: 'eurc' }
]

/**
 * The currencies customers may pay this shop in, separate from the one its
 * prices are listed in. The pricing currency is always accepted; the seller
 * turns the other two on or off, and buyers pick in the cart when more than
 * one is on.
 */
const acceptedCurrencies = ref<SupportedCurrency[]>(['sol'])

/** Money settings save on their own, without the details form's Save. */
const currencyBusy = ref(false)
const acceptedBusy = ref(false)
const moneyFailure = ref('')
const currencyModalOpen = ref(false)
const pendingCurrency = ref<SupportedCurrency | null>(null)
const pendingCurrencyLabel = computed(() =>
  pendingCurrency.value ? currencySymbol(pendingCurrency.value) : ''
)

watch(currencyModalOpen, (open) => {
  if (!open) pendingCurrency.value = null
})

function requestCurrencyChange(value: unknown): void {
  const next = typeof value === 'string' ? value as SupportedCurrency : null
  if (!next || next === savedShop.value.currency || currencyBusy.value || acceptedBusy.value) return
  if (!currencyOptions.some(option => option.value === next)) return
  moneyFailure.value = ''
  pendingCurrency.value = next
  currencyModalOpen.value = true
}

function cancelCurrencyChange(): void {
  currencyModalOpen.value = false
  pendingCurrency.value = null
}

async function toggleAccepted(currency: SupportedCurrency): Promise<void> {
  if (currency === savedShop.value.currency || acceptedBusy.value || currencyBusy.value) return
  const next = acceptedCurrencies.value.includes(currency)
    ? acceptedCurrencies.value.filter(item => item !== currency)
    : [...acceptedCurrencies.value, currency]
  const nextAccepted = resolveAcceptedCurrencies(next, savedShop.value.currency)
  acceptedBusy.value = true
  moneyFailure.value = ''
  try {
    const shop = await api.updateShop(props.shopId, {
      name: savedShop.value.name,
      description: savedShop.value.description,
      image_url: savedShop.value.image_url,
      currency: savedShop.value.currency,
      accepted_currencies: nextAccepted
    })
    applySavedShop(shop)
  } catch (error) {
    moneyFailure.value = apiErrorMessage(error, t('shopEditor.saveFailure'))
  } finally {
    acceptedBusy.value = false
  }
}

/** The unit as it is written after a price field. */
const unitLabel = computed(() => currencySymbol(shopCurrency.value))

/** A price typed in the shop's currency, in that currency's base units. */
const priceBaseUnits = computed(() => {
  const typed = Number(productPrice.value)
  if (!Number.isFinite(typed) || typed <= 0) return 0
  return shopCurrency.value === 'sol' ? solToLamports(typed) : Math.round(typed * 1_000_000)
})

const formOpen = ref(false)
const productName = ref('')
const productDetails = ref('')
const productCategory = ref('')
const productImage = ref('')
const productPrice = ref('')
const productBusy = ref(false)
const productFailure = ref('')

const canSubmitProduct = computed(() =>
  !productBusy.value
  && !currencyBusy.value
  && productName.value.trim().length > 0
  && priceBaseUnits.value > 0
)

// Renaming and deleting here reach every product under the heading at once.
const categoriesOpen = ref(false)
const editingCategory = ref<string | null>(null)
const renameCategoryValue = ref('')
const newCategoryName = ref('')
const categoryBusy = ref(false)
const categoryFailure = ref('')
const canSaveRename = computed(() => {
  const next = renameCategoryValue.value.trim()
  return !categoryBusy.value && !currencyBusy.value && next.length > 0 && next !== editingCategory.value
})
const canAddCategory = computed(() => {
  const next = newCategoryName.value.trim()
  return !categoryBusy.value
    && !currencyBusy.value
    && next.length > 0
    && !managedCategories.value.some(category => category.name.toLowerCase() === next.toLowerCase())
})

function openCategories() {
  if (currencyBusy.value) return
  categoryFailure.value = ''
  editingCategory.value = null
  renameCategoryValue.value = ''
  newCategoryName.value = ''
  categoriesOpen.value = true
}

async function addCategory(): Promise<void> {
  if (!canAddCategory.value) return
  categoryBusy.value = true
  categoryFailure.value = ''
  try {
    categoryOptions.value = await api.addCategory(props.shopId, newCategoryName.value.trim())
    newCategoryName.value = ''
  } catch (error) {
    categoryFailure.value = apiErrorMessage(error, t('shopEditor.categoryAddFailure'))
  } finally {
    categoryBusy.value = false
  }
}

function startRename(name: string) {
  categoryFailure.value = ''
  editingCategory.value = name
  renameCategoryValue.value = name
}

function cancelRename() {
  editingCategory.value = null
  renameCategoryValue.value = ''
}

async function renameCategory(name: string): Promise<void> {
  if (!canSaveRename.value || currencyBusy.value) return
  const next = renameCategoryValue.value.trim()
  categoryBusy.value = true
  categoryFailure.value = ''
  try {
    categoryOptions.value = await api.renameCategory(props.shopId, name, next)
    products.value = products.value.map(product =>
      product.category === name ? { ...product, category: next } : product
    )
    if (categoryFilter.value === name) categoryFilter.value = next
    if (productCategory.value === name) productCategory.value = next
    editingCategory.value = null
    renameCategoryValue.value = ''
  } catch (error) {
    categoryFailure.value = apiErrorMessage(error, t('shopEditor.categoryRenameFailure'))
  } finally {
    categoryBusy.value = false
  }
}

async function deleteCategory(name: string): Promise<void> {
  if (currencyBusy.value) return
  const confirmed = window.confirm(
    t('shopEditor.categoryDeleteConfirm', { name })
  )
  if (!confirmed) return
  categoryBusy.value = true
  categoryFailure.value = ''
  productFailure.value = ''
  try {
    categoryOptions.value = await api.deleteCategory(props.shopId, name)
    products.value = products.value.map(product =>
      product.category === name ? { ...product, category: '' } : product
    )
    if (categoryFilter.value === name) categoryFilter.value = 'all'
    if (productCategory.value === name) productCategory.value = ''
    if (editingCategory.value === name) cancelRename()
  } catch (error) {
    const message = apiErrorMessage(error, t('shopEditor.categoryDeleteFailure'))
    if (categoriesOpen.value) categoryFailure.value = message
    else productFailure.value = message
  } finally {
    categoryBusy.value = false
  }
}

/** A stored price in the reader's own money, when the rate is known. */
function priceHint(amount: number): string | null {
  const value = fiatValueOf(shopCurrency.value, amount, rates.value, currency.value)
  return value === null ? null : formatFiat(value, currency.value)
}

/**
 * A price moved from one currency's base units to another's, through the SOL
 * rate — the only ratio the app knows. `null` while a rate it needs is missing,
 * so a change is refused rather than saved at a guessed price.
 */
function convertPrice(
  amount: number,
  from: SupportedCurrency,
  to: SupportedCurrency
): number | null {
  if (from === to) return amount
  const usd = fiatValueOf(from, amount, rates.value, 'usd')
  if (usd === null) return null
  if (to === 'usdc') return Math.max(1, Math.round(usd * 1_000_000))
  if (to === 'eurc') {
    const inEur = fiatValueOf('usdc', Math.round(usd * 1_000_000), rates.value, 'eur')
    return inEur === null ? null : Math.max(1, Math.round(inEur * 1_000_000))
  }
  const rate = rates.value?.usd
  if (!rate) return null
  return Math.max(1, Math.round((usd / rate) * 1_000_000_000))
}

function applyShop(shop: ShopWithProducts): void {
  applySavedShop(shop)
  const look = resolveShopAppearance(shop)
  applyLook(look)
  savedLook.value = { ...look }
  products.value = shop.products
}

/** Whether the seller has something open that a late read would disturb. */
function midEdit(): boolean {
  return editingDetails.value || designOpen.value || formOpen.value
    || currencyModalOpen.value || discountModalOpen.value || categoriesOpen.value
    || currencyBusy.value || acceptedBusy.value
}

/**
 * Draws the shop from the last read, when there is one, so coming back from a
 * product does not start from an empty page. `load` then brings it up to date.
 */
function showCached(): void {
  const cached = peekShopCache(props.shopId)
  if (!cached.shop || !cached.discounts) return
  applyShop(cached.shop)
  discountCodes.value = cached.discounts
  categoryOptions.value = cached.categories ?? []
  loading.value = false
}

async function load() {
  const refreshing = !loading.value
  const stamp = shopCacheStamp(props.shopId)
  loadFailure.value = ''
  try {
    const [shop, categories, discounts] = await Promise.all([
      api.get(props.shopId),
      // Neither list keeps the shop from opening: a failed one keeps what is
      // shown, which is empty on a first visit.
      api.categories(props.shopId).catch(() => categoryOptions.value),
      api.shopDiscounts(props.shopId).catch(() => discountCodes.value)
    ])
    // The seller was quicker than the read: what they see is newer, or is
    // being edited, so it stays.
    if (refreshing && (midEdit() || shopCacheStamp(props.shopId) !== stamp)) return
    applyShop(shop)
    categoryOptions.value = categories
    discountCodes.value = discounts
  } catch (error) {
    // Offline, the kept copy still stands; a refusal has already dropped it.
    if (refreshing && peekShopCache(props.shopId).shop) return
    loadFailure.value = apiErrorMessage(error, t('shopEditor.loadFailure'))
  } finally {
    loading.value = false
  }
}

/** A number input can hold a number or a string, so read both as text. */
function inputText(value: string | number | null | undefined): string {
  return value === null || value === undefined ? '' : String(value)
}

function toDiscountBaseUnits(raw: string | number | null | undefined): number | null {
  const value = Number(inputText(raw))
  if (!Number.isFinite(value) || value <= 0) return null
  return shopCurrency.value === 'sol' ? solToLamports(value) : Math.round(value * 1_000_000)
}

function parseDiscountLimit(raw: string | number | null | undefined): number | null | 'invalid' {
  const trimmed = inputText(raw).trim()
  if (!trimmed) return null
  const value = Number(trimmed)
  if (!Number.isInteger(value) || value < 1) return 'invalid'
  return value
}

const canSubmitDiscount = computed(() => {
  if (discountBusy.value || !inputText(discountCode.value).trim()) return false
  if (discountKind.value === 'percent') {
    const percent = Number(discountPercent.value)
    if (!Number.isInteger(percent) || percent < 1 || percent > 99) return false
    if (inputText(discountMax.value).trim() && !toDiscountBaseUnits(discountMax.value)) return false
  } else if (!toDiscountBaseUnits(discountFixed.value)) {
    return false
  }
  const perCustomer = parseDiscountLimit(discountPerCustomer.value)
  const total = parseDiscountLimit(discountMaxUses.value)
  if (perCustomer === 'invalid' || total === 'invalid') return false
  if (perCustomer !== null && total !== null && perCustomer > total) return false
  return true
})

function openDiscount() {
  if (currencyBusy.value) return
  discountCode.value = ''
  discountKind.value = 'percent'
  discountPercent.value = '10'
  discountFixed.value = ''
  discountMax.value = ''
  discountPerCustomer.value = ''
  discountMaxUses.value = ''
  discountFormFailure.value = ''
  discountModalOpen.value = true
}

function setDiscountKind(value: unknown) {
  discountKind.value = value === 'fixed' ? 'fixed' : 'percent'
}

async function submitDiscount() {
  if (!canSubmitDiscount.value) return
  discountBusy.value = true
  discountFormFailure.value = ''
  try {
    const perCustomer = parseDiscountLimit(discountPerCustomer.value)
    const total = parseDiscountLimit(discountMaxUses.value)
    const body = {
      code: inputText(discountCode.value).trim(),
      kind: discountKind.value,
      ...(discountKind.value === 'percent'
        ? {
            percent_off: Number(discountPercent.value),
            max_discount: inputText(discountMax.value).trim()
              ? toDiscountBaseUnits(discountMax.value)
              : null
          }
        : { amount_off: toDiscountBaseUnits(discountFixed.value) ?? 0 }),
      per_customer_limit: perCustomer === 'invalid' ? null : perCustomer,
      max_uses: total === 'invalid' ? null : total
    }
    const created = await api.createShopDiscount(props.shopId, body)
    discountCodes.value = [created, ...discountCodes.value]
    discountModalOpen.value = false
  } catch (error) {
    discountFormFailure.value = apiErrorMessage(error, t('shopEditor.discountCreateFailure'))
  } finally {
    discountBusy.value = false
  }
}

function discountSummary(discount: ShopDiscount): string {
  if (discount.kind === 'fixed') {
    return t('shopEditor.discountFixedSummary', {
      amount: priceInCurrency(discount.amount_off, shopCurrency.value)
    })
  }
  const base = t('shopEditor.discountPercentSummary', { percent: discount.percent_off })
  if (!discount.max_discount) return base
  const cap = t('shopEditor.discountCapSummary', {
    amount: priceInCurrency(discount.max_discount, shopCurrency.value)
  })
  return `${base} · ${cap}`
}

function discountLimits(discount: ShopDiscount): string {
  const parts: string[] = []
  if (discount.per_customer_limit) {
    parts.push(t('shopEditor.discountLimitCustomer', { count: discount.per_customer_limit }))
  }
  if (discount.max_uses) {
    parts.push(t('shopEditor.discountLimitTotal', { count: discount.max_uses }))
  }
  if (!parts.length) parts.push(t('shopEditor.discountUnlimited'))
  if (discount.used) parts.push(t('shopEditor.discountUsed', { count: discount.used }))
  return parts.join(' · ')
}

async function removeDiscountCode(discount: ShopDiscount) {
  if (currencyBusy.value) return
  const confirmed = window.confirm(t('shopEditor.discountRemoveConfirm', { code: discount.code }))
  if (!confirmed) return
  discountsFailure.value = ''
  try {
    await api.deleteShopDiscount(props.shopId, discount.id)
    discountCodes.value = discountCodes.value.filter(item => item.id !== discount.id)
  } catch (error) {
    discountsFailure.value = apiErrorMessage(error, t('shopEditor.discountDeleteFailure'))
  }
}

function productBody(product: Product, price: number) {
  return {
    name: product.name,
    details: product.details,
    category: product.category,
    price_lamports: price
  }
}

/**
 * Same number, new currency: the displayed amount stays as typed, while the
 * stored base units follow the new currency's decimals (SOL counts nine,
 * stablecoins six). No exchange rate is used.
 */
function keepNumberPrice(
  amount: number,
  from: SupportedCurrency,
  to: SupportedCurrency
): number {
  if (from === to) return amount
  const fromDecimals = currencyDecimals(from)
  const toDecimals = currencyDecimals(to)
  const scaled = toDecimals >= fromDecimals
    ? amount * 10 ** (toDecimals - fromDecimals)
    : Math.round(amount / 10 ** (fromDecimals - toDecimals))
  return Math.max(1, scaled)
}

/**
 * Applies a pricing-currency change only after the seller picks what happens to
 * the current prices. Every product and variant is rewritten first when the
 * prices move; keeping the numbers only rescales their base units. A failure
 * puts back what was already rewritten, so a shop is never half in one
 * currency and half in the other.
 */
async function confirmCurrencyChange(recalculate: boolean): Promise<void> {
  const next = pendingCurrency.value
  if (!next || currencyBusy.value || acceptedBusy.value) return
  currencyModalOpen.value = false
  currencyBusy.value = true
  moneyFailure.value = ''

  const previous = savedShop.value.currency
  const original = [...products.value]
  const converted: Product[] = []
  const convertedVariants: { product: Product, variant: Product['variants'][number] }[] = []
  const originalDiscounts = [...discountCodes.value]
  const updatedDiscounts: ShopDiscount[] = []
  const nextAccepted = resolveAcceptedCurrencies(
    [next, ...savedShop.value.accepted_currencies],
    next
  )

  try {
    if (next !== previous && recalculate && !rates.value
      && (products.value.length || originalDiscounts.some(discount =>
        discount.kind === 'fixed' || discount.max_discount))) {
      throw new Error(t('shopEditor.ratesNeeded'))
    }
    if (next !== previous && products.value.length) {
      for (const product of original) {
        // Every price the menu holds moves together: the default, then each
        // variant with a price of its own. A variant that follows the default
        // needs nothing — it resolves to the moved price.
        for (const variant of product.variants.filter(variant => variant.price_lamports !== null)) {
          const variantPrice = recalculate
            ? convertPrice(variant.price_lamports!, previous, next)
            : keepNumberPrice(variant.price_lamports!, previous, next)
          if (variantPrice === null) throw new Error(t('shopEditor.ratesNeeded'))
          await api.updateVariant(props.shopId, product.id, variant.id, {
            name: variant.name,
            price_lamports: variantPrice
          })
          convertedVariants.push({ product, variant })
        }
        const price = recalculate
          ? convertPrice(product.price_lamports, previous, next)
          : keepNumberPrice(product.price_lamports, previous, next)
        if (price === null) throw new Error(t('shopEditor.ratesNeeded'))
        const updated = await api.updateProduct(props.shopId, product.id, productBody(product, price))
        converted.push(product)
        products.value = products.value.map(item => (item.id === updated.id ? updated : item))
      }
    }

    // Fixed amounts and caps are stored in the shop's pricing currency too, so
    // they move with the menu prices.
    if (next !== previous && originalDiscounts.length) {
      if (recalculate && !rates.value) throw new Error(t('shopEditor.ratesNeeded'))
      for (const discount of originalDiscounts) {
        if (discount.kind !== 'fixed' && !discount.max_discount) continue
        const body: { amount_off?: number, max_discount?: number } = {}
        if (discount.kind === 'fixed' && discount.amount_off > 0) {
          const amount = recalculate
            ? convertPrice(discount.amount_off, previous, next)
            : keepNumberPrice(discount.amount_off, previous, next)
          if (amount === null) throw new Error(t('shopEditor.ratesNeeded'))
          body.amount_off = amount
        }
        if (discount.max_discount) {
          const cap = recalculate
            ? convertPrice(discount.max_discount, previous, next)
            : keepNumberPrice(discount.max_discount, previous, next)
          if (cap === null) throw new Error(t('shopEditor.ratesNeeded'))
          body.max_discount = cap
        }
        const updated = await api.updateShopDiscount(props.shopId, discount.id, body)
        updatedDiscounts.push(discount)
        discountCodes.value = discountCodes.value.map(item => (item.id === updated.id ? updated : item))
      }
    }

    const shop = await api.updateShop(props.shopId, {
      name: savedShop.value.name,
      description: savedShop.value.description,
      image_url: savedShop.value.image_url,
      currency: next,
      accepted_currencies: nextAccepted
    })
    applySavedShop(shop)
  } catch (error) {
    for (const discount of updatedDiscounts) {
      const body: { amount_off?: number, max_discount?: number } = {}
      if (discount.kind === 'fixed') body.amount_off = discount.amount_off
      if (discount.max_discount) body.max_discount = discount.max_discount
      await api.updateShopDiscount(props.shopId, discount.id, body)
        .catch(() => { /* the refresh below shows what the API actually kept */ })
    }
    discountCodes.value = originalDiscounts
    // Undo every price this attempt already rewrote, including variants of a
    // product whose own update then failed.
    for (const { product, variant } of convertedVariants) {
      await api.updateVariant(props.shopId, product.id, variant.id, {
        name: variant.name,
        price_lamports: variant.price_lamports!
      }).catch(() => { /* the refresh below shows what the API actually kept */ })
    }
    for (const product of converted) {
      await api.updateProduct(props.shopId, product.id, productBody(product, product.price_lamports))
        .catch(() => { /* the refresh below shows what the API actually kept */ })
    }
    products.value = original
    moneyFailure.value = converted.length || convertedVariants.length || updatedDiscounts.length
      ? t('shopEditor.currencyChangeFailure')
      : priceErrorMessage(error, t, t('shopEditor.saveFailure'))
  } finally {
    currencyBusy.value = false
    pendingCurrency.value = null
  }
}

/** Saves the shop details form: name, description and image only. */
async function saveShop() {
  if (!shopName.value.trim() || savingShop.value || currencyBusy.value || acceptedBusy.value) return
  savingShop.value = true
  failure.value = ''
  try {
    const shop = await api.updateShop(props.shopId, {
      name: shopName.value.trim(),
      description: shopDescription.value.trim(),
      image_url: shopImage.value.trim(),
      currency: savedShop.value.currency,
      accepted_currencies: savedShop.value.accepted_currencies
    })
    editingDetails.value = false
    applySavedShop(shop)
  } catch (error) {
    failure.value = apiErrorMessage(error, t('shopEditor.saveFailure'))
  } finally {
    savingShop.value = false
  }
}

async function saveAppearance() {
  if (savingAppearance.value) return
  savingAppearance.value = true
  appearanceFailure.value = ''
  appearanceSaved.value = false
  try {
    const saved = await api.updateShopAppearance(props.shopId, appearance.value)
    const look = resolveShopAppearance(saved)
    applyLook(look)
    savedLook.value = { ...look }
    appearanceSaved.value = true
    designOpen.value = false
    accentPickerOpen.value = false
  } catch (error) {
    appearanceFailure.value = apiErrorMessage(error, t('shopEditor.appearanceSaveFailure'))
  } finally {
    savingAppearance.value = false
  }
}

function resetForm() {
  productName.value = ''
  productDetails.value = ''
  productCategory.value = ''
  productImage.value = ''
  productPrice.value = ''
  productFailure.value = ''
}

function openAdd() {
  if (currencyBusy.value) return
  resetForm()
  formOpen.value = true
}

/**
 * Editing opens the product's own page: its variants, their prices and which
 * one is the default are more than a sheet over the list can hold.
 */
function openEdit(product: Product) {
  if (currencyBusy.value) return
  return navigateTo(`/shops/${props.shopId}/products/${product.id}`)
}

function closeForm() {
  formOpen.value = false
  resetForm()
}

async function submitProduct() {
  if (!canSubmitProduct.value || currencyBusy.value) return
  productBusy.value = true
  productFailure.value = ''
  try {
    const body = {
      name: productName.value.trim(),
      details: productDetails.value.trim(),
      category: productCategory.value.trim(),
      image_url: productImage.value.trim(),
      price_lamports: priceBaseUnits.value
    }
    // A heading the seller typed is remembered for this shop, so the next
    // product can pick it from the list instead of typing it again.
    if (body.category) {
      void api.addCategory(props.shopId, body.category)
        .then((names) => { categoryOptions.value = names })
        .catch(() => { /* the product saved; the suggestion can wait */ })
    }
    products.value = [...products.value, await api.createProduct(props.shopId, body)]
    closeForm()
  } catch (error) {
    productFailure.value = priceErrorMessage(error, t, t('shopEditor.productFailureTitle'))
  } finally {
    productBusy.value = false
  }
}

async function removeProduct(product: Product) {
  if (currencyBusy.value) return
  const confirmed = window.confirm(
    t('shopEditor.removeConfirm', { name: product.name })
  )
  if (!confirmed) return

  productFailure.value = ''
  try {
    await api.deleteProduct(props.shopId, product.id)
    products.value = products.value.filter(item => item.id !== product.id)
  } catch (error) {
    productFailure.value = apiErrorMessage(error, t('shopEditor.productFailureTitle'))
  }
}

/** "1 product" / "2 products", in whatever forms the locale defines. */
function productCount(count: number) {
  return t('shopEditor.products', { count }, count)
}

/** "1 variant" / "3 variants": how many ways the product is sold. */
function variantCount(count: number) {
  return t('shopEditor.variants', { count }, count)
}

showCached()

onMounted(() => {
  void load()
})
</script>

<template>
  <div class="flex flex-col gap-6">
    <UAlert
      v-if="loadFailure"
      color="error"
      variant="subtle"
      icon="i-lucide-circle-alert"
      :title="$t('shopEditor.loadFailureTitle')"
      :description="loadFailure"
    />

    <p
      v-else-if="loading"
      class="py-8 text-center text-sm text-muted"
    >
      {{ $t('shopEditor.loading') }}
    </p>

    <template v-else>
      <UCard class="min-w-0">
        <template #header>
          <div class="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between sm:gap-3">
            <div>
              <h2 class="text-base font-semibold whitespace-nowrap">
                {{ $t('shopEditor.detailsTitle') }}
              </h2>
              <p class="text-sm text-muted">
                {{ $t('shopEditor.detailsSubtitle') }}
              </p>
            </div>
            <div class="flex shrink-0 flex-wrap items-center gap-2 self-start">
              <UBadge
                color="neutral"
                variant="subtle"
                class="whitespace-nowrap"
              >
                {{ productsNarrowing
                  ? $t('shopEditor.productsFiltered', { shown: filteredProducts.length, total: products.length }, products.length)
                  : productCount(products.length) }}
              </UBadge>
              <UButton
                :label="$t('shopEditor.designTitle')"
                icon="i-lucide-palette"
                color="neutral"
                variant="soft"
                size="sm"
                :aria-expanded="designOpen"
                aria-controls="shop-design-section"
                @click="toggleDesign"
              />
              <UButton
                v-if="!editingDetails"
                :label="$t('shopEditor.editShop')"
                icon="i-lucide-pencil"
                color="neutral"
                variant="soft"
                size="sm"
                :disabled="currencyBusy || acceptedBusy"
                aria-controls="shop-details-form"
                @click="startEditDetails"
              />
            </div>
          </div>
        </template>

        <div class="flex flex-col gap-4">
          <!-- The default look: what the seller set, read back in one place. -->
          <div
            v-if="!editingDetails"
            class="flex flex-col gap-4"
          >
            <div class="flex items-start gap-3">
              <RemoteImage
                :src="shopImage"
                :name="shopName"
                :seed="props.shopId"
                :alt="shopName"
                class="size-12 shrink-0 rounded-xl"
              />
              <div class="min-w-0">
                <p class="text-sm font-medium break-words">
                  {{ shopName }}
                </p>
                <p
                  v-if="shopDescription"
                  class="text-sm text-muted break-words"
                >
                  {{ shopDescription }}
                </p>
              </div>
            </div>
          </div>

          <!-- Editing swaps that summary for the fields and their Save. -->
          <div
            v-else
            id="shop-details-form"
            class="flex flex-col gap-3"
          >
            <!-- Each field on its own row: the name and the description are two
                 things to write, not one line to fill. -->
            <UFormField :label="$t('shopEditor.nameLabel')">
              <UInput
                v-model="shopName"
                class="w-full"
                :maxlength="48"
              />
            </UFormField>
            <UFormField :label="$t('shopEditor.descriptionLabel')">
              <UInput
                v-model="shopDescription"
                class="w-full"
                :placeholder="$t('shopEditor.descriptionPlaceholder')"
                :maxlength="MAX_DESCRIPTION_LENGTH"
              />
            </UFormField>

            <!-- The shop's picture: a link to a host of the seller's own,
                 which each customer's browser draws and this app never opens. -->
            <UFormField
              :label="$t('shopEditor.imageLabel')"
              :help="$t('shopEditor.imageHelp')"
            >
              <div class="flex items-center gap-3">
                <RemoteImage
                  :src="shopImage"
                  :name="shopName"
                  :seed="props.shopId"
                  :alt="shopName"
                  class="size-12 shrink-0 rounded-xl"
                />
                <UInput
                  v-model="shopImage"
                  type="url"
                  class="min-w-0 flex-1"
                  :placeholder="$t('shopEditor.imagePlaceholder')"
                  :maxlength="512"
                />
              </div>
            </UFormField>

            <UAlert
              v-if="failure"
              color="error"
              variant="subtle"
              icon="i-lucide-circle-alert"
              :title="$t('shopEditor.saveFailureTitle')"
              :description="failure"
            />

            <div class="flex flex-wrap items-center justify-end gap-2">
              <UButton
                :label="$t('common.cancel')"
                color="neutral"
                variant="ghost"
                :disabled="savingShop"
                @click="cancelEditDetails"
              />
              <UButton
                :label="$t('shopEditor.saveShop')"
                icon="i-lucide-check"
                :loading="savingShop"
                :disabled="!shopName.trim() || savingShop || currencyBusy || acceptedBusy"
                @click="saveShop"
              />
            </div>
          </div>

          <!-- Money settings save on their own, so changing them needs no
               Edit or Save. -->
          <div class="flex flex-col gap-3 border-t border-default pt-4">
            <!-- One currency for the whole menu, saved with the shop: this is
                 the money every payment from it is charged in. -->
            <UFormField
              :label="$t('shopEditor.pricesInLabel')"
              :help="$t('shopEditor.pricesInHelp')"
            >
              <USelect
                :model-value="savedCurrency"
                :items="currencyOptions"
                class="w-full sm:w-48"
                :disabled="currencyBusy || acceptedBusy"
                :aria-label="$t('shopEditor.priceUnitAria')"
                @update:model-value="requestCurrencyChange"
              />
            </UFormField>

            <!-- Which currencies a customer may pay in. Kept apart from the
                 pricing currency; at least the pricing currency is always on. -->
            <UFormField
              :label="$t('shopEditor.acceptedLabel')"
              :help="$t('shopEditor.acceptedHelp')"
            >
              <div class="flex flex-wrap items-center gap-2">
                <UButton
                  v-for="option in currencyOptions"
                  :key="option.value"
                  size="sm"
                  :label="option.label"
                  :icon="acceptedCurrencies.includes(option.value) ? 'i-lucide-check' : undefined"
                  :color="acceptedCurrencies.includes(option.value) ? 'primary' : 'neutral'"
                  :variant="acceptedCurrencies.includes(option.value) ? 'soft' : 'outline'"
                  :aria-pressed="acceptedCurrencies.includes(option.value)"
                  :disabled="currencyBusy || acceptedBusy || option.value === savedCurrency"
                  @click="toggleAccepted(option.value)"
                />
              </div>
            </UFormField>

            <UAlert
              v-if="moneyFailure"
              color="error"
              variant="subtle"
              icon="i-lucide-circle-alert"
              :title="$t('shopEditor.saveFailureTitle')"
              :description="moneyFailure"
            />
          </div>

          <!-- The design controls open inside this card on demand. -->
          <div
            v-if="designOpen"
            id="shop-design-section"
            ref="designSection"
            class="flex flex-col gap-5 border-t border-default pt-5 scroll-mt-20"
          >
            <div class="flex flex-wrap items-center justify-between gap-2">
              <div>
                <h3 class="text-sm font-semibold">
                  {{ $t('shopEditor.designTitle') }}
                </h3>
                <p class="text-sm text-muted">
                  {{ $t('shopEditor.designSubtitle') }}
                </p>
              </div>
              <UBadge
                v-if="!activeTemplate"
                color="neutral"
                variant="subtle"
                class="shrink-0 whitespace-nowrap"
              >
                {{ $t('shopEditor.customDesign') }}
              </UBadge>
            </div>
            <!-- Ready-made looks: picking one fills the controls below, which
                 stay editable so a template is a starting point, not a lock. -->
            <div class="flex flex-col gap-2">
              <p class="text-xs font-medium text-muted uppercase tracking-wide">
                {{ $t('shopEditor.templatesLabel') }}
              </p>
              <div class="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
                <button
                  v-for="template in SHOP_TEMPLATES"
                  :key="template.id"
                  type="button"
                  :data-template="template.id"
                  :aria-pressed="activeTemplate === template.id"
                  class="flex flex-col gap-2 rounded-xl border p-3 text-start transition-colors"
                  :class="activeTemplate === template.id
                    ? 'border-primary ring-2 ring-primary/30'
                    : 'border-default hover:border-primary/50'"
                  @click="applyTemplate(template)"
                >
                  <span
                    class="flex w-full flex-col gap-1.5 overflow-hidden rounded-lg border border-default/70 p-2"
                    :class="shopFontClass(template.font)"
                    :style="[shopAccentStyle(template.accent), shopSurfaceStyle(template.theme)]"
                  >
                    <span
                      class="flex items-center gap-1.5"
                      :class="template.theme === 'bold' ? 'rounded-md bg-primary px-1.5 py-1' : ''"
                    >
                      <span class="size-3 shrink-0 rounded-full bg-primary" />
                      <span
                        class="h-1.5 w-10 rounded-full"
                        :class="template.theme === 'bold' ? 'bg-white/80' : 'bg-elevated'"
                      />
                    </span>
                    <span
                      v-if="template.layout === 'grid'"
                      class="grid grid-cols-2 gap-1"
                    >
                      <span
                        v-for="cell in 4"
                        :key="cell"
                        class="flex flex-col gap-1 rounded border border-default/70 p-1"
                      >
                        <span
                          class="h-4 rounded-sm"
                          :style="{ background: `color-mix(in oklab, ${template.accent} 22%, transparent)` }"
                        />
                        <span class="h-1 w-3/4 rounded-full bg-elevated" />
                      </span>
                    </span>
                    <span
                      v-else
                      class="flex flex-col gap-1"
                    >
                      <span
                        v-for="row in 2"
                        :key="row"
                        class="flex items-center gap-1 rounded border border-default/60 px-1 py-0.5"
                      >
                        <span
                          class="size-2 rounded-full"
                          :style="{ background: `color-mix(in oklab, ${template.accent} 30%, transparent)` }"
                        />
                        <span class="h-1 flex-1 rounded-full bg-elevated" />
                      </span>
                    </span>
                  </span>
                  <span class="flex items-center justify-between gap-2">
                    <span class="text-sm font-medium">{{ $t(template.nameKey) }}</span>
                    <UIcon
                      v-if="activeTemplate === template.id"
                      name="i-lucide-check"
                      class="size-4 text-primary"
                    />
                  </span>
                  <span class="text-xs text-muted">{{ $t(template.hintKey) }}</span>
                </button>
              </div>
            </div>

            <!-- A small live preview: the same accent, typeface and surface the
                 customer page draws, before saving. -->
            <div
              class="relative flex items-center justify-between gap-3 overflow-hidden rounded-xl border p-4"
              :class="[
                shopFontClass(appearance.font),
                appearance.theme === 'bold' ? 'border-transparent text-white' : 'border-default'
              ]"
              :style="appearance.theme === 'bold'
                ? [shopAccentStyle(appearance.accent), {
                  background: 'linear-gradient(135deg, var(--shop-accent), color-mix(in oklab, var(--shop-accent) 62%, black))',
                  color: '#fff'
                }]
                : [shopAccentStyle(appearance.accent), shopSurfaceStyle(appearance.theme)]"
            >
              <span
                v-if="appearance.pattern !== 'none'"
                :class="shopPatternClass(appearance.pattern, appearance.theme)"
                aria-hidden="true"
              />
              <div class="relative flex min-w-0 items-center gap-3">
                <span
                  class="flex size-10 shrink-0 items-center justify-center rounded-xl text-xs font-semibold text-white"
                  :style="{ background: `linear-gradient(135deg, ${appearance.accent}, color-mix(in oklab, ${appearance.accent} 55%, black))` }"
                >
                  {{ shopName.slice(0, 1).toUpperCase() || '·' }}
                </span>
                <div class="min-w-0">
                  <p class="truncate text-sm font-semibold">
                    {{ shopName || $t('shopEditor.designTitle') }}
                  </p>
                  <p
                    v-if="shopDescription"
                    class="truncate text-xs"
                    :class="appearance.theme === 'bold' ? 'text-white/80' : 'text-muted'"
                  >
                    {{ shopDescription }}
                  </p>
                </div>
              </div>
              <span
                class="relative inline-flex shrink-0 items-center rounded-lg bg-primary px-3 py-1.5 text-xs font-medium"
                :class="appearance.theme === 'bold' ? 'rounded-md' : ''"
                :style="{ color: 'var(--shop-accent-ink, #fff)' }"
              >
                {{ $t('shopMenu.pay') }}
              </span>
            </div>

            <div class="grid gap-4 sm:grid-cols-2">
              <UFormField :label="$t('shopEditor.surfaceLabel')">
                <USelect
                  :model-value="shopTheme"
                  :items="themeItems"
                  class="w-full"
                  @update:model-value="setTheme"
                />
              </UFormField>
              <UFormField :label="$t('shopEditor.fontLabel')">
                <USelect
                  :model-value="shopFont"
                  :items="fontItems"
                  class="w-full"
                  @update:model-value="setFont"
                />
              </UFormField>
              <UFormField :label="$t('shopEditor.layoutLabel')">
                <USelect
                  :model-value="shopLayout"
                  :items="layoutItems"
                  class="w-full"
                  @update:model-value="setLayout"
                />
              </UFormField>
              <UFormField :label="$t('shopEditor.colorModeLabel')">
                <USelect
                  :model-value="shopColorMode"
                  :items="colorModeItems"
                  class="w-full"
                  @update:model-value="setColorMode"
                />
              </UFormField>
              <UFormField :label="$t('shopEditor.accentLabel')">
                <div class="flex flex-wrap items-center gap-2">
                  <button
                    v-for="swatch in ACCENT_SWATCHES"
                    :key="swatch"
                    type="button"
                    class="size-8 rounded-full border-2 transition-transform hover:scale-110"
                    :class="appearance.accent === swatch ? 'border-default ring-2 ring-primary' : 'border-default/60'"
                    :style="{ background: swatch }"
                    :aria-label="swatch"
                    :aria-pressed="appearance.accent === swatch"
                    @click="pickAccent(swatch)"
                  />
                  <UPopover v-model:open="accentPickerOpen">
                    <button
                      type="button"
                      class="flex size-8 cursor-pointer items-center justify-center rounded-full border-2 border-dashed border-default text-muted hover:border-primary"
                      :title="$t('shopEditor.accentCustom')"
                      :aria-label="$t('shopEditor.accentCustom')"
                    >
                      <UIcon
                        name="i-lucide-pipette"
                        class="size-4"
                      />
                    </button>
                    <template #content>
                      <div class="flex flex-col gap-3 p-4">
                        <p class="text-xs font-medium text-muted uppercase tracking-wide">
                          {{ $t('shopEditor.accentCustom') }}
                        </p>
                        <UColorPicker
                          :model-value="appearance.accent"
                          @update:model-value="pickAccent"
                        />
                        <span class="text-center text-xs text-muted tabular-nums">{{ appearance.accent }}</span>
                      </div>
                    </template>
                  </UPopover>
                  <span class="text-xs text-muted tabular-nums">{{ appearance.accent }}</span>
                </div>
              </UFormField>
              <UFormField
                :label="$t('shopEditor.patternLabel')"
                class="sm:col-span-2"
              >
                <div
                  class="grid grid-cols-3 gap-2 sm:grid-cols-6"
                  :style="{ '--shop-accent': appearance.accent }"
                >
                  <button
                    v-for="option in patternItems"
                    :key="option.value"
                    type="button"
                    :data-pattern="option.value"
                    :aria-label="option.label"
                    :aria-pressed="appearance.pattern === option.value"
                    class="flex flex-col gap-1.5 rounded-lg border p-1.5 text-start transition-colors"
                    :class="appearance.pattern === option.value
                      ? 'border-primary ring-2 ring-primary'
                      : 'border-default hover:border-primary/60'"
                    @click="setPattern(option.value)"
                  >
                    <span class="relative block h-16 overflow-hidden rounded-md border border-default/60 bg-default/40">
                      <span
                        v-if="option.value !== 'none'"
                        :class="[shopPatternClass(option.value), patternThumbClass]"
                        aria-hidden="true"
                      />
                      <span
                        v-else
                        class="absolute inset-0 flex items-center justify-center text-muted"
                      >
                        <UIcon
                          name="i-lucide-ban"
                          class="size-4"
                        />
                      </span>
                    </span>
                    <span class="truncate text-xs font-medium">{{ option.label }}</span>
                  </button>
                </div>
              </UFormField>
            </div>

            <UAlert
              v-if="appearanceFailure"
              color="error"
              variant="subtle"
              icon="i-lucide-circle-alert"
              :title="$t('shopEditor.appearanceSaveFailureTitle')"
              :description="appearanceFailure"
            />

            <div class="flex flex-wrap items-center justify-end gap-2">
              <UButton
                :label="$t('common.cancel')"
                color="neutral"
                variant="ghost"
                :disabled="savingAppearance"
                @click="cancelDesign"
              />
              <UButton
                :label="$t('shopEditor.saveAppearance')"
                icon="i-lucide-palette"
                :loading="savingAppearance"
                :disabled="savingAppearance"
                @click="saveAppearance"
              />
            </div>
          </div>

          <p
            v-if="appearanceSaved && !designOpen"
            class="flex items-center gap-1.5 text-sm text-success"
          >
            <UIcon
              name="i-lucide-check"
              class="size-4"
            />
            {{ $t('shopEditor.appearanceSaved') }}
          </p>
        </div>
      </UCard>

      <UCard class="min-w-0">
        <template #header>
          <div class="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between sm:gap-3">
            <div>
              <h2 class="text-base font-semibold whitespace-nowrap">
                {{ $t('shopEditor.productsTitle') }}
              </h2>
              <p class="text-sm text-muted">
                {{ $t('shopEditor.productsSubtitle') }}
              </p>
              <p class="text-xs text-muted">
                {{ $t('shopEditor.pricesInCharged', { currency: unitLabel }) }}
              </p>
            </div>
            <!-- The way to add a product stays at the top of the list: at sixty
                 products the form at the bottom was a page of scrolling away. -->
            <div class="flex shrink-0 items-center gap-2 self-start">
              <UButton
                icon="i-lucide-tags"
                color="neutral"
                variant="soft"
                size="sm"
                square
                :disabled="categoryBusy || currencyBusy"
                :aria-label="$t('shopEditor.manageCategories')"
                :title="$t('shopEditor.manageCategories')"
                @click="openCategories"
              />
              <UPopover v-model:open="filtersOpen">
                <UButton
                  icon="i-lucide-sliders-horizontal"
                  :color="filtersActive ? 'primary' : 'neutral'"
                  variant="soft"
                  size="sm"
                  square
                  :aria-label="$t('shopEditor.filters')"
                  :title="$t('shopEditor.filters')"
                />
                <template #content>
                  <div class="flex w-72 flex-col gap-3 p-4">
                    <UFormField :label="$t('shopEditor.filterCategory')">
                      <USelect
                        v-model="categoryFilter"
                        :items="categoryFilterItems"
                        class="w-full"
                      />
                    </UFormField>
                    <UFormField :label="$t('shopEditor.filterStock')">
                      <USelect
                        v-model="stockFilter"
                        :items="stockItems"
                        class="w-full"
                      />
                    </UFormField>
                    <UFormField :label="$t('shopEditor.viewLabel')">
                      <USelect
                        v-model="viewMode"
                        :items="viewItems"
                        class="w-full"
                      />
                    </UFormField>
                    <div class="flex items-center justify-between gap-2">
                      <UButton
                        :label="$t('shopEditor.resetFilters')"
                        color="neutral"
                        variant="ghost"
                        size="sm"
                        :disabled="!filtersActive"
                        @click="resetFilters"
                      />
                      <UButton
                        :label="$t('common.done')"
                        size="sm"
                        @click="filtersOpen = false"
                      />
                    </div>
                  </div>
                </template>
              </UPopover>
              <UButton
                :label="$t('shopEditor.addProduct')"
                icon="i-lucide-plus"
                size="sm"
                :disabled="currencyBusy"
                @click="openAdd"
              />
            </div>
          </div>
        </template>

        <div class="flex flex-col gap-4">
          <template v-if="products.length">
            <!-- Finding one product by name, like the reference search on the
                 history; the filter popover stays in the header beside Add. -->
            <div class="flex items-end gap-2">
              <UFormField
                :label="$t('shopEditor.searchLabel')"
                class="min-w-0 flex-1"
              >
                <UInput
                  v-model="productQuery"
                  :maxlength="MAX_SEARCH_LENGTH"
                  icon="i-lucide-search"
                  :placeholder="$t('shopEditor.searchPlaceholder')"
                  class="w-full"
                  spellcheck="false"
                />
              </UFormField>
              <UButton
                v-if="productsNarrowing"
                :label="$t('common.clear')"
                icon="i-lucide-x"
                color="neutral"
                variant="ghost"
                size="sm"
                class="shrink-0"
                @click="clearProductFilters"
              />
            </div>
            <p
              v-if="!filteredProducts.length"
              class="text-sm text-muted"
            >
              {{ $t('shopEditor.noMatchingProducts') }}
            </p>
            <div
              v-else
              class="flex flex-col gap-4"
            >
              <div
                v-for="group in productGroups"
                :key="group.key"
                class="flex flex-col gap-1"
              >
                <!-- The tree view files each product under its heading; the
                     flat list is one group with no heading. -->
                <h3 v-if="group.label">
                  <button
                    type="button"
                    class="flex w-full items-center gap-1.5 text-start text-xs font-medium text-muted uppercase tracking-wide transition-colors hover:text-default"
                    :aria-expanded="!isGroupCollapsed(group.key)"
                    @click="toggleGroup(group.key)"
                  >
                    <UIcon
                      name="i-lucide-chevron-right"
                      class="size-3.5 shrink-0 transition-transform"
                      :class="isGroupCollapsed(group.key) ? '' : 'rotate-90'"
                      aria-hidden="true"
                    />
                    <UIcon
                      name="i-lucide-folder"
                      class="size-3.5 shrink-0"
                      aria-hidden="true"
                    />
                    {{ group.label }}
                    <span class="font-normal normal-case tabular-nums">· {{ group.items.length }}</span>
                  </button>
                </h3>
                <ul
                  v-if="!group.label || !isGroupCollapsed(group.key)"
                  class="flex flex-col divide-y divide-default"
                >
                  <li
                    v-for="product in group.items"
                    :key="product.id"
                    class="flex min-w-0 items-start justify-between gap-3 py-2"
                  >
                    <RemoteImage
                      :src="product.image_url"
                      :name="product.name"
                      :seed="product.id"
                      :alt="product.name"
                      class="size-10 shrink-0 rounded-lg"
                    />

                    <div class="min-w-0 flex-1">
                      <p
                        class="flex flex-wrap items-center gap-1.5 text-sm font-medium break-words"
                        :class="product.sold_out ? 'text-muted' : ''"
                      >
                        <!--
                          Struck here rather than on the row: a flex row's line-through
                          reaches every item in it, the "Sold out" badge included.
                        -->
                        <span :class="product.sold_out ? 'line-through' : ''">{{ product.name }}</span>
                        <UBadge
                          v-if="product.sold_out"
                          color="error"
                          variant="subtle"
                          size="sm"
                        >
                          {{ $t('common.soldOut') }}
                        </UBadge>
                        <UBadge
                          v-if="product.category"
                          color="neutral"
                          variant="subtle"
                          size="sm"
                          :class="product.sold_out ? 'line-through' : ''"
                        >
                          {{ product.category }}
                        </UBadge>
                      </p>
                      <p
                        v-if="product.details"
                        class="text-xs text-muted break-words"
                      >
                        {{ product.details }}
                      </p>
                      <!-- Each option with its own price. A single option is the
                           product itself, so it has no list; turning options off
                           removes all but the default. -->
                      <ul
                        v-if="product.variants.length > 1"
                        class="mt-1 flex flex-col gap-0.5"
                        data-testid="product-options"
                      >
                        <li
                          v-for="variant in product.variants"
                          :key="variant.id"
                          class="flex flex-wrap items-baseline gap-x-2 text-xs text-muted"
                          :class="product.sold_out ? 'line-through' : ''"
                        >
                          <span class="min-w-0 break-words">{{ variant.name }}</span>
                          <span class="tabular-nums">{{ priceInCurrency(variant.resolved_price_lamports, shopCurrency) }}</span>
                        </li>
                      </ul>
                    </div>
                    <div class="flex shrink-0 items-center gap-1.5">
                      <!-- The price of the default variant, and how many ways the
                           product is sold. They are edited on the product's own
                           page. -->
                      <div class="flex flex-col items-end">
                        <span class="text-sm tabular-nums">{{ priceInCurrency(product.price_lamports, shopCurrency) }}</span>
                        <span
                          v-if="priceHint(product.price_lamports)"
                          class="text-xs text-muted tabular-nums"
                        >
                          ≈ {{ priceHint(product.price_lamports) }}
                        </span>
                        <span
                          v-if="product.variants.length > 1"
                          class="text-xs text-muted"
                        >
                          {{ variantCount(product.variants.length) }}
                        </span>
                      </div>
                      <UButton
                        icon="i-lucide-pencil"
                        color="neutral"
                        variant="ghost"
                        size="xs"
                        square
                        :disabled="currencyBusy"
                        :aria-label="$t('shopEditor.editAria', { name: product.name })"
                        @click="openEdit(product)"
                      />
                      <UButton
                        icon="i-lucide-trash-2"
                        color="error"
                        variant="ghost"
                        size="xs"
                        square
                        :disabled="currencyBusy"
                        :aria-label="$t('shopEditor.removeAria', { name: product.name })"
                        @click="removeProduct(product)"
                      />
                    </div>
                  </li>
                </ul>
              </div>
            </div>
          </template>
          <p
            v-else
            class="text-sm text-muted"
          >
            {{ $t('shopEditor.emptyProducts') }}
          </p>

          <UAlert
            v-if="productFailure && !formOpen"
            color="error"
            variant="subtle"
            icon="i-lucide-circle-alert"
            :title="$t('shopEditor.productFailureTitle')"
            :description="productFailure"
          />
        </div>
      </UCard>

      <UCard class="min-w-0">
        <template #header>
          <div class="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between sm:gap-3">
            <div>
              <h2 class="text-base font-semibold whitespace-nowrap">
                {{ $t('shopEditor.discountsTitle') }}
              </h2>
              <p class="text-sm text-muted">
                {{ $t('shopEditor.discountsSubtitle') }}
              </p>
            </div>
            <div class="flex shrink-0 items-center gap-2 self-start">
              <UBadge
                color="neutral"
                variant="subtle"
                class="whitespace-nowrap"
              >
                {{ discountCodes.length }}
              </UBadge>
              <UButton
                :label="$t('shopEditor.addDiscount')"
                icon="i-lucide-plus"
                size="sm"
                :disabled="currencyBusy"
                @click="openDiscount"
              />
            </div>
          </div>
        </template>

        <div class="flex flex-col gap-4">
          <ul
            v-if="discountCodes.length"
            class="flex flex-col divide-y divide-default"
          >
            <li
              v-for="discount in discountCodes"
              :key="discount.id"
              class="flex min-w-0 items-start justify-between gap-3 py-2.5 first:pt-0 last:pb-0"
            >
              <div class="min-w-0 flex-1">
                <p class="flex flex-wrap items-center gap-1.5 text-sm font-medium">
                  <UIcon
                    name="i-lucide-tag"
                    class="size-3.5 shrink-0"
                    aria-hidden="true"
                  />
                  <span class="break-all">{{ discount.code }}</span>
                </p>
                <p class="text-xs text-muted break-words">
                  {{ discountSummary(discount) }}
                </p>
                <p class="text-xs text-muted break-words">
                  {{ discountLimits(discount) }}
                </p>
              </div>
              <UButton
                icon="i-lucide-trash-2"
                color="error"
                variant="ghost"
                size="xs"
                square
                :disabled="currencyBusy"
                :aria-label="$t('shopEditor.discountRemoveAria', { code: discount.code })"
                :title="$t('shopEditor.discountRemoveAria', { code: discount.code })"
                @click="removeDiscountCode(discount)"
              />
            </li>
          </ul>
          <p
            v-else
            class="text-sm text-muted"
          >
            {{ $t('shopEditor.noDiscounts') }}
          </p>
          <UAlert
            v-if="discountsFailure"
            color="error"
            variant="subtle"
            icon="i-lucide-circle-alert"
            :title="$t('shopEditor.discountCreateFailureTitle')"
            :description="discountsFailure"
          />
        </div>
      </UCard>
    </template>

    <!-- Changing the pricing currency is a money decision: keep the numbers
         as typed, or recalculate every product price into the new currency.
         Closing the sheet leaves the shop in its old currency. -->
    <UModal
      v-model:open="currencyModalOpen"
      :title="$t('shopEditor.currencyModalTitle')"
      :description="$t('shopEditor.currencyModalDescription', { currency: pendingCurrencyLabel })"
    >
      <template #footer>
        <div class="flex w-full flex-col-reverse gap-2 sm:flex-row sm:justify-end">
          <UButton
            :label="$t('common.cancel')"
            color="neutral"
            variant="ghost"
            :disabled="currencyBusy"
            @click="cancelCurrencyChange"
          />
          <UButton
            :label="$t('shopEditor.keepPriceNumbers')"
            color="neutral"
            variant="soft"
            :loading="currencyBusy"
            :disabled="currencyBusy"
            @click="confirmCurrencyChange(false)"
          />
          <UButton
            :label="$t('shopEditor.recalculatePrices')"
            icon="i-lucide-calculator"
            :loading="currencyBusy"
            :disabled="currencyBusy"
            @click="confirmCurrencyChange(true)"
          />
        </div>
      </template>
    </UModal>

    <!-- One product at a time, in a sheet over the list: adding or editing
         never pushes the catalogue down, and closing it loses nothing. -->
    <UModal
      v-model:open="formOpen"
      :title="$t('shopEditor.addProductTitle')"
    >
      <template #body>
        <div class="flex flex-col gap-3">
          <div class="grid gap-3 sm:grid-cols-2">
            <UFormField :label="$t('shopEditor.productLabel')">
              <UInput
                v-model="productName"
                class="w-full"
                :placeholder="$t('shopEditor.productPlaceholder')"
                :maxlength="32"
              />
            </UFormField>
            <UFormField :label="$t('shopEditor.priceLabel')">
              <div class="flex items-center gap-2">
                <UInput
                  v-model="productPrice"
                  type="number"
                  min="0"
                  :step="shopCurrency === 'sol' ? '0.001' : '0.01'"
                  class="min-w-0 flex-1"
                  :placeholder="$t('shopEditor.pricePlaceholder')"
                />
                <!-- The unit is the shop's, so it is written here rather than
                     offered again as a choice on every product. -->
                <span class="w-12 shrink-0 text-sm text-muted tabular-nums">{{ unitLabel }}</span>
              </div>
            </UFormField>
            <UFormField
              :label="$t('shopEditor.categoryLabel')"
              :help="$t('shopEditor.categoryHelp')"
              class="sm:col-span-2"
            >
              <div class="relative">
                <UInput
                  v-model="productCategory"
                  class="w-full"
                  :placeholder="$t('shopEditor.categoryPlaceholder')"
                  :maxlength="32"
                  :aria-expanded="categoryOpen"
                  aria-autocomplete="list"
                  @focus="categoryOpen = true"
                  @input="categoryOpen = true"
                  @keydown.esc="categoryOpen = false"
                />
                <!-- The shop's own headings, filtered as the seller types, each
                     with the way to stop suggesting it. -->
                <ul
                  v-if="categoryOpen && categorySuggestions.length"
                  class="absolute z-20 mt-1 w-full overflow-hidden rounded-lg border border-default bg-default shadow-lg"
                >
                  <li
                    v-for="name in categorySuggestions"
                    :key="name"
                    class="flex items-center justify-between gap-2 px-1"
                  >
                    <button
                      type="button"
                      class="min-w-0 flex-1 truncate px-2 py-2 text-left text-sm hover:bg-elevated"
                      @click="pickCategory(name)"
                    >
                      {{ name }}
                    </button>
                    <UButton
                      icon="i-lucide-trash-2"
                      color="neutral"
                      variant="ghost"
                      size="xs"
                      :disabled="categoryBusy"
                      :aria-label="$t('shopEditor.categoryDelete', { name })"
                      @click.stop="deleteCategory(name)"
                    />
                  </li>
                </ul>
                <p
                  v-else-if="categoryOpen"
                  class="mt-1 text-xs text-muted"
                >
                  {{ $t('shopEditor.categoryNew') }}
                </p>
              </div>
            </UFormField>
            <UFormField
              :label="$t('shopEditor.detailsLabel')"
              :help="$t('shopEditor.detailsHelp')"
              class="sm:col-span-2"
            >
              <UInput
                v-model="productDetails"
                class="w-full"
                :placeholder="$t('shopEditor.detailsPlaceholder')"
                :maxlength="160"
              />
            </UFormField>
            <UFormField
              :label="$t('shopEditor.imageLabel')"
              :help="$t('shopEditor.imageHelp')"
              class="sm:col-span-2"
            >
              <div class="flex items-center gap-3">
                <RemoteImage
                  :src="productImage"
                  :name="productName"
                  :seed="props.shopId"
                  :alt="productName"
                  class="size-10 shrink-0 rounded-lg"
                />
                <UInput
                  v-model="productImage"
                  type="url"
                  class="min-w-0 flex-1"
                  :placeholder="$t('shopEditor.imagePlaceholder')"
                  :maxlength="512"
                />
              </div>
            </UFormField>
          </div>

          <p
            v-if="shopCurrency !== 'sol' && !rates"
            class="text-xs text-muted"
          >
            {{ $t('shopEditor.readingRate') }}
          </p>

          <UAlert
            v-if="productFailure"
            color="error"
            variant="subtle"
            icon="i-lucide-circle-alert"
            :title="$t('shopEditor.productFailureTitle')"
            :description="productFailure"
          />
        </div>
      </template>

      <template #footer>
        <div class="flex w-full items-center justify-end gap-2">
          <UButton
            :label="$t('common.cancel')"
            color="neutral"
            variant="ghost"
            @click="closeForm"
          />
          <UButton
            :label="$t('shopEditor.addProduct')"
            icon="i-lucide-plus"
            :loading="productBusy"
            :disabled="!canSubmitProduct"
            @click="submitProduct"
          />
        </div>
      </template>
    </UModal>

    <!-- One shop discount code: its type, value, cap and usage limits. -->
    <UModal
      v-model:open="discountModalOpen"
      :title="$t('shopEditor.addDiscount')"
    >
      <template #body>
        <div class="flex flex-col gap-3">
          <UFormField :label="$t('shopEditor.discountCodeLabel')">
            <UInput
              v-model="discountCode"
              class="w-full"
              :placeholder="$t('shopEditor.discountCodePlaceholder')"
              :maxlength="32"
              spellcheck="false"
              autocomplete="off"
            />
          </UFormField>
          <UFormField :label="$t('shopEditor.discountKindLabel')">
            <USelect
              :model-value="discountKind"
              :items="discountKindItems"
              class="w-full"
              @update:model-value="setDiscountKind"
            />
          </UFormField>
          <UFormField
            v-if="discountKind === 'percent'"
            :label="$t('shopEditor.discountPercentLabel')"
          >
            <UInput
              v-model="discountPercent"
              type="number"
              min="1"
              max="99"
              class="w-full"
            />
          </UFormField>
          <UFormField
            v-else
            :label="$t('shopEditor.discountFixedLabel')"
          >
            <div class="flex items-center gap-2">
              <UInput
                v-model="discountFixed"
                type="number"
                min="0"
                :step="shopCurrency === 'sol' ? '0.001' : '0.01'"
                class="min-w-0 flex-1"
              />
              <span class="w-12 shrink-0 text-sm text-muted tabular-nums">{{ unitLabel }}</span>
            </div>
          </UFormField>
          <UFormField
            v-if="discountKind === 'percent'"
            :label="$t('shopEditor.discountMaxLabel')"
            :help="$t('shopEditor.discountMaxHelp')"
          >
            <div class="flex items-center gap-2">
              <UInput
                v-model="discountMax"
                type="number"
                min="0"
                :step="shopCurrency === 'sol' ? '0.001' : '0.01'"
                class="min-w-0 flex-1"
                :placeholder="$t('shopEditor.discountMaxPlaceholder')"
              />
              <span class="w-12 shrink-0 text-sm text-muted tabular-nums">{{ unitLabel }}</span>
            </div>
          </UFormField>
          <div class="grid gap-3 sm:grid-cols-2">
            <UFormField
              :label="$t('shopEditor.discountPerCustomerLabel')"
              :help="$t('shopEditor.discountPerCustomerHelp')"
            >
              <UInput
                v-model="discountPerCustomer"
                type="number"
                min="1"
                class="w-full"
                :placeholder="$t('shopEditor.discountLimitPlaceholder')"
              />
            </UFormField>
            <UFormField
              :label="$t('shopEditor.discountTotalLabel')"
              :help="$t('shopEditor.discountTotalHelp')"
            >
              <UInput
                v-model="discountMaxUses"
                type="number"
                min="1"
                class="w-full"
                :placeholder="$t('shopEditor.discountLimitPlaceholder')"
              />
            </UFormField>
          </div>
          <UAlert
            v-if="discountFormFailure"
            color="error"
            variant="subtle"
            icon="i-lucide-circle-alert"
            :title="$t('shopEditor.discountCreateFailureTitle')"
            :description="discountFormFailure"
          />
        </div>
      </template>
      <template #footer>
        <div class="flex w-full items-center justify-end gap-2">
          <UButton
            :label="$t('common.cancel')"
            color="neutral"
            variant="ghost"
            :disabled="discountBusy"
            @click="discountModalOpen = false"
          />
          <UButton
            :label="$t('shopEditor.addDiscount')"
            icon="i-lucide-plus"
            :loading="discountBusy"
            :disabled="!canSubmitDiscount"
            @click="submitDiscount"
          />
        </div>
      </template>
    </UModal>

    <!-- Every product under a heading moves, or loses it, in one action. -->
    <UModal
      v-model:open="categoriesOpen"
      :title="$t('shopEditor.categoriesTitle')"
      :description="$t('shopEditor.categoriesSubtitle')"
    >
      <template #body>
        <div class="flex flex-col gap-3">
          <UAlert
            v-if="categoryFailure"
            color="error"
            variant="subtle"
            icon="i-lucide-circle-alert"
            :title="$t('shopEditor.categoryFailureTitle')"
            :description="categoryFailure"
          />
          <div class="flex items-end gap-2">
            <UFormField
              :label="$t('shopEditor.categoryNewLabel')"
              class="min-w-0 flex-1"
            >
              <UInput
                v-model="newCategoryName"
                class="w-full"
                :maxlength="32"
                :placeholder="$t('shopEditor.categoryPlaceholder')"
                @keydown.enter="addCategory"
              />
            </UFormField>
            <UButton
              :label="$t('shopEditor.categoryAdd')"
              icon="i-lucide-plus"
              size="sm"
              :loading="categoryBusy"
              :disabled="!canAddCategory"
              @click="addCategory"
            />
          </div>
          <ul class="flex max-h-80 flex-col divide-y divide-default overflow-y-auto">
            <li
              v-for="category in managedCategories"
              :key="category.name"
              class="flex items-center gap-1.5 py-2"
            >
              <template v-if="editingCategory === category.name">
                <UInput
                  v-model="renameCategoryValue"
                  class="min-w-0 flex-1"
                  :maxlength="32"
                  :aria-label="$t('shopEditor.categoryNewLabel')"
                  @keydown.enter="renameCategory(category.name)"
                  @keydown.esc="cancelRename"
                />
                <UButton
                  icon="i-lucide-check"
                  size="sm"
                  square
                  :loading="categoryBusy"
                  :disabled="!canSaveRename"
                  :aria-label="$t('shopEditor.categorySave')"
                  :title="$t('shopEditor.categorySave')"
                  @click="renameCategory(category.name)"
                />
                <UButton
                  icon="i-lucide-x"
                  color="neutral"
                  variant="ghost"
                  size="sm"
                  square
                  :disabled="categoryBusy"
                  :aria-label="$t('common.cancel')"
                  :title="$t('common.cancel')"
                  @click="cancelRename"
                />
              </template>
              <template v-else>
                <span class="min-w-0 flex-1 truncate text-sm">{{ category.name }}</span>
                <span class="shrink-0 text-xs text-muted tabular-nums whitespace-nowrap">
                  {{ productCount(category.count) }}
                </span>
                <UButton
                  icon="i-lucide-pencil"
                  color="neutral"
                  variant="ghost"
                  size="xs"
                  square
                  :disabled="categoryBusy"
                  :aria-label="$t('shopEditor.categoryRenameAria', { name: category.name })"
                  :title="$t('shopEditor.categoryRenameAria', { name: category.name })"
                  @click="startRename(category.name)"
                />
                <UButton
                  icon="i-lucide-trash-2"
                  color="error"
                  variant="ghost"
                  size="xs"
                  square
                  :disabled="categoryBusy"
                  :aria-label="$t('shopEditor.categoryDelete', { name: category.name })"
                  :title="$t('shopEditor.categoryDelete', { name: category.name })"
                  @click="deleteCategory(category.name)"
                />
              </template>
            </li>
          </ul>
        </div>
      </template>
      <template #footer>
        <div class="flex w-full justify-end">
          <UButton
            :label="$t('common.done')"
            size="sm"
            @click="categoriesOpen = false"
          />
        </div>
      </template>
    </UModal>
  </div>
</template>
