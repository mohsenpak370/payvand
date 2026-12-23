<script setup lang="ts">
import type { Product, ShopFont, ShopLayout, ShopPattern, ShopTheme } from '~/composables/useShop'
import { priceInCurrency } from '~/composables/useShop'
import { resolveAcceptedCurrencies } from '#shared/shop'
import type { SupportedCurrency } from '~/composables/usePaymentApi'
import { readStoredObject, writeStoredObject } from '~/utils/persistedJson'
import type { ShopTemplate } from '~/utils/shopTheme'
import {
  activeTemplateId,
  resolveShopAppearance,
  SHOP_TEMPLATES,
  shopAccentStyle,
  shopFontClass,
  shopPatternClass,
  shopSurfaceStyle
} from '~/utils/shopTheme'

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
    .filter(name => !typed || (name.toLowerCase().includes(typed) && name.toLowerCase() !== typed))
    .slice(0, 6)
})

async function loadCategories(): Promise<void> {
  try {
    categoryOptions.value = await api.categories(props.shopId)
  } catch {
    // A list that cannot be read leaves the input a plain field, not a broken form.
    categoryOptions.value = []
  }
}

function pickCategory(name: string): void {
  productCategory.value = name
  categoryOpen.value = false
}

const shopName = ref('')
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
const savingAppearance = ref(false)
const appearanceFailure = ref('')
const appearanceSaved = ref(false)

const appearance = computed(() => resolveShopAppearance({
  theme: shopTheme.value,
  accent: shopAccent.value,
  font: shopFont.value,
  layout: shopLayout.value,
  pattern: shopPattern.value
}))
const activeTemplate = computed(() => activeTemplateId(appearance.value))

const ACCENT_SWATCHES = ['#3f65e8', '#b45309', '#be185d', '#047857', '#1d4ed8', '#111827']

const themeItems = computed<{ label: string, value: ShopTheme }[]>(() => [
  { label: t('shopEditor.surfaceClassic'), value: 'classic' },
  { label: t('shopEditor.surfaceSoft'), value: 'soft' },
  { label: t('shopEditor.surfaceBold'), value: 'bold' }
])

const fontItems = computed<{ label: string, value: ShopFont }[]>(() => [
  { label: t('shopEditor.fontSans'), value: 'sans' },
  { label: t('shopEditor.fontSerif'), value: 'serif' },
  { label: t('shopEditor.fontMono'), value: 'mono' }
])

const layoutItems = computed<{ label: string, value: ShopLayout }[]>(() => [
  { label: t('shopEditor.layoutList'), value: 'list' },
  { label: t('shopEditor.layoutGrid'), value: 'grid' }
])

const patternItems = computed<{ label: string, value: ShopPattern }[]>(() => [
  { label: t('shopEditor.patternNone'), value: 'none' },
  { label: t('shopEditor.patternFashion'), value: 'fashion' },
  { label: t('shopEditor.patternFood'), value: 'food' },
  { label: t('shopEditor.patternFastfood'), value: 'fastfood' },
  { label: t('shopEditor.patternBeauty'), value: 'beauty' },
  { label: t('shopEditor.patternGrocery'), value: 'grocery' }
])

function applyTemplate(template: ShopTemplate) {
  shopTheme.value = template.theme
  shopAccent.value = template.accent
  shopFont.value = template.font
  shopLayout.value = template.layout
  appearanceSaved.value = false
}

function pickAccent(accent: string) {
  shopAccent.value = accent
  appearanceSaved.value = false
}

function pickAccentFromEvent(event: Event) {
  const input = event.target as HTMLInputElement | null
  if (input) pickAccent(input.value)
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

const loading = ref(true)
const savingShop = ref(false)
/** Set when the shop itself could not be opened — the page shows nothing else. */
const loadFailure = ref('')
const failure = ref('')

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

// Changing what the menu prices in keeps that currency accepted too.
watch(shopCurrency, (next) => {
  if (!acceptedCurrencies.value.includes(next)) {
    acceptedCurrencies.value = [next, ...acceptedCurrencies.value]
  }
})

function toggleAccepted(currency: SupportedCurrency) {
  if (currency === shopCurrency.value) return
  acceptedCurrencies.value = acceptedCurrencies.value.includes(currency)
    ? acceptedCurrencies.value.filter(item => item !== currency)
    : [...acceptedCurrencies.value, currency]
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
  && productName.value.trim().length > 0
  && priceBaseUnits.value > 0
)

// Renaming and deleting here reach every product under the heading at once.
const categoriesOpen = ref(false)
const editingCategory = ref<string | null>(null)
const renameCategoryValue = ref('')
const categoryBusy = ref(false)
const categoryFailure = ref('')
const canSaveRename = computed(() => {
  const next = renameCategoryValue.value.trim()
  return !categoryBusy.value && next.length > 0 && next !== editingCategory.value
})

function openCategories() {
  categoryFailure.value = ''
  editingCategory.value = null
  renameCategoryValue.value = ''
  categoriesOpen.value = true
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
  if (!canSaveRename.value) return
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

async function load() {
  loading.value = true
  loadFailure.value = ''
  try {
    const shop = await api.get(props.shopId)
    await loadCategories()
    shopName.value = shop.name
    shopDescription.value = shop.description
    shopImage.value = shop.image_url
    shopCurrency.value = shop.currency
    savedCurrency.value = shop.currency
    acceptedCurrencies.value = resolveAcceptedCurrencies(shop.accepted_currencies, shop.currency)
    const look = resolveShopAppearance(shop)
    shopTheme.value = look.theme
    shopAccent.value = look.accent
    shopFont.value = look.font
    shopLayout.value = look.layout
    shopPattern.value = look.pattern
    products.value = shop.products
  } catch (error) {
    loadFailure.value = apiErrorMessage(error, t('shopEditor.loadFailure'))
  } finally {
    loading.value = false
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
 * Saves the shop. Changing the currency changes what every stored price means,
 * so the catalogue is converted first — in the currency the prices were saved
 * in — and the shop only starts charging the new one once all of it has moved.
 * A failure puts back what was already rewritten, so a shop is never half in
 * one currency and half in the other.
 */
async function saveShop() {
  if (!shopName.value.trim() || savingShop.value) return
  savingShop.value = true
  failure.value = ''

  const previous = savedCurrency.value
  const next = shopCurrency.value
  const original = [...products.value]
  const converted: Product[] = []

  try {
    if (next !== previous && products.value.length) {
      if (!rates.value) throw new Error(t('shopEditor.ratesNeeded'))
      for (const product of original) {
        // Every price the menu holds moves through the same rate: the default,
        // then each variant that carries a price of its own. A variant that
        // follows the default needs nothing — it resolves to the moved price.
        for (const variant of product.variants.filter(variant => variant.price_lamports !== null)) {
          const variantPrice = convertPrice(variant.price_lamports!, previous, next)
          if (variantPrice === null) throw new Error(t('shopEditor.ratesNeeded'))
          await api.updateVariant(props.shopId, product.id, variant.id, {
            name: variant.name,
            price_lamports: variantPrice
          })
        }
        const price = convertPrice(product.price_lamports, previous, next)
        if (price === null) throw new Error(t('shopEditor.ratesNeeded'))
        const updated = await api.updateProduct(props.shopId, product.id, productBody(product, price))
        converted.push(product)
        products.value = products.value.map(item => (item.id === updated.id ? updated : item))
      }
    }

    const shop = await api.updateShop(props.shopId, {
      name: shopName.value.trim(),
      description: shopDescription.value.trim(),
      image_url: shopImage.value.trim(),
      currency: next,
      accepted_currencies: acceptedCurrencies.value
    })
    shopName.value = shop.name
    shopDescription.value = shop.description
    shopImage.value = shop.image_url
    shopCurrency.value = shop.currency
    savedCurrency.value = shop.currency
    acceptedCurrencies.value = resolveAcceptedCurrencies(shop.accepted_currencies, shop.currency)
  } catch (error) {
    // Undo the prices this attempt already rewrote, oldest first: each
    // variant's own price, then the default (which the others follow).
    for (const product of converted) {
      for (const variant of product.variants.filter(variant => variant.price_lamports !== null)) {
        await api.updateVariant(props.shopId, product.id, variant.id, {
          name: variant.name,
          price_lamports: variant.price_lamports!
        }).catch(() => { /* the refresh below shows what the API actually kept */ })
      }
      await api.updateProduct(props.shopId, product.id, productBody(product, product.price_lamports))
        .catch(() => { /* the refresh below shows what the API actually kept */ })
    }
    products.value = original
    failure.value = converted.length
      ? t('shopEditor.currencyChangeFailure')
      : apiErrorMessage(error, t('shopEditor.saveFailure'))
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
    shopTheme.value = look.theme
    shopAccent.value = look.accent
    shopFont.value = look.font
    shopLayout.value = look.layout
    shopPattern.value = look.pattern
    appearanceSaved.value = true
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
  resetForm()
  formOpen.value = true
}

/**
 * Editing opens the product's own page: its variants, their prices and which
 * one is the default are more than a sheet over the list can hold.
 */
function openEdit(product: Product) {
  return navigateTo(`/shops/${props.shopId}/products/${product.id}`)
}

function closeForm() {
  formOpen.value = false
  resetForm()
}

async function submitProduct() {
  if (!canSubmitProduct.value) return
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
    productFailure.value = apiErrorMessage(error, t('shopEditor.productFailureTitle'))
  } finally {
    productBusy.value = false
  }
}

async function removeProduct(product: Product) {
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
            <UBadge
              color="neutral"
              variant="subtle"
              class="shrink-0 whitespace-nowrap"
            >
              {{ productsNarrowing
                ? $t('shopEditor.productsFiltered', { shown: filteredProducts.length, total: products.length }, products.length)
                : productCount(products.length) }}
            </UBadge>
          </div>
        </template>

        <div class="flex flex-col gap-4">
          <!-- Each field on its own row: the name and the description are two
               things to write, not one line to fill. -->
          <div class="flex flex-col gap-3">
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
                :maxlength="160"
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

            <!-- One currency for the whole menu, saved with the shop: this is
                 the money every payment from it is charged in. -->
            <UFormField
              :label="$t('shopEditor.pricesInLabel')"
              :help="$t('shopEditor.pricesInHelp')"
            >
              <USelect
                v-model="shopCurrency"
                :items="currencyOptions"
                class="w-full sm:w-48"
                :aria-label="$t('shopEditor.priceUnitAria')"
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
                  :disabled="option.value === shopCurrency"
                  @click="toggleAccepted(option.value)"
                />
              </div>
            </UFormField>
          </div>

          <UAlert
            v-if="failure"
            color="error"
            variant="subtle"
            icon="i-lucide-circle-alert"
            :title="$t('shopEditor.saveFailureTitle')"
            :description="failure"
          />

          <UButton
            :label="$t('shopEditor.saveShop')"
            icon="i-lucide-check"
            :loading="savingShop"
            :disabled="!shopName.trim() || savingShop"
            class="self-start"
            @click="saveShop"
          />
        </div>
      </UCard>

      <UCard class="min-w-0">
        <template #header>
          <div class="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between sm:gap-3">
            <div>
              <h2 class="text-base font-semibold whitespace-nowrap">
                {{ $t('shopEditor.designTitle') }}
              </h2>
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
        </template>

        <div class="flex flex-col gap-5">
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
            class="relative flex items-center justify-between gap-3 overflow-hidden rounded-xl border border-default p-4"
            :class="shopFontClass(appearance.font)"
            :style="[shopAccentStyle(appearance.accent), shopSurfaceStyle(appearance.theme)]"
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
                  class="truncate text-xs text-muted"
                >
                  {{ shopDescription }}
                </p>
              </div>
            </div>
            <span
              class="relative inline-flex shrink-0 items-center rounded-lg bg-primary px-3 py-1.5 text-xs font-medium text-white"
              :class="appearance.theme === 'bold' ? 'rounded-md' : ''"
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
                <label
                  class="relative flex size-8 cursor-pointer items-center justify-center overflow-hidden rounded-full border-2 border-dashed border-default text-xs text-muted hover:border-primary"
                  :title="$t('shopEditor.accentCustom')"
                >
                  <input
                    type="color"
                    :value="appearance.accent"
                    class="absolute inset-0 size-full cursor-pointer opacity-0"
                    :aria-label="$t('shopEditor.accentCustom')"
                    @input="pickAccentFromEvent"
                  >
                  <UIcon
                    name="i-lucide-pipette"
                    class="size-4"
                  />
                </label>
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
                  <span class="relative block h-10 overflow-hidden rounded-md border border-default/60 bg-default/40">
                    <span
                      v-if="option.value !== 'none'"
                      :class="shopPatternClass(option.value)"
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

          <div class="flex flex-wrap items-center justify-end gap-3">
            <span
              v-if="appearanceSaved"
              class="flex items-center gap-1.5 text-sm text-success"
            >
              <UIcon
                name="i-lucide-check"
                class="size-4"
              />
              {{ $t('shopEditor.appearanceSaved') }}
            </span>
            <UButton
              :label="$t('shopEditor.saveAppearance')"
              icon="i-lucide-palette"
              :loading="savingAppearance"
              :disabled="savingAppearance"
              @click="saveAppearance"
            />
          </div>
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
                :disabled="!productCategories.length || categoryBusy"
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
                    </div>
                    <div class="flex shrink-0 items-center gap-1.5">
                      <!-- The price of the default variant, and how many ways the
                           product is sold. The variants themselves are on the
                           product's own page. -->
                      <div class="flex flex-col items-end">
                        <span class="text-sm tabular-nums">{{ priceInCurrency(product.price_lamports, shopCurrency) }}</span>
                        <span
                          v-if="priceHint(product.price_lamports)"
                          class="text-xs text-muted tabular-nums"
                        >
                          ≈ {{ priceHint(product.price_lamports) }}
                        </span>
                        <span class="text-xs text-muted">
                          {{ variantCount(product.variants.length) }}
                        </span>
                      </div>
                      <UButton
                        icon="i-lucide-pencil"
                        color="neutral"
                        variant="ghost"
                        size="xs"
                        square
                        :aria-label="$t('shopEditor.editAria', { name: product.name })"
                        @click="openEdit(product)"
                      />
                      <UButton
                        icon="i-lucide-trash-2"
                        color="error"
                        variant="ghost"
                        size="xs"
                        square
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
    </template>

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
          <ul class="flex max-h-80 flex-col divide-y divide-default overflow-y-auto">
            <li
              v-for="category in productCategories"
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
