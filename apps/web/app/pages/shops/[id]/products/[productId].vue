<script setup lang="ts">
// One product of one shop: what it is called, and the ways it is sold.
//
// Every product has at least one variant, and one of them is the default — the
// first created, until the seller picks another. The default's price is what
// the product costs and what the menu shows; a variant with an empty price
// follows it, which the field says beside the input. The payment page lists
// each variant as its own choice, at the price it resolves to.
import type { Product, ProductVariant, ShopWithProducts } from '~/composables/useShop'
import { priceInCurrency } from '~/composables/useShop'
import { httpStatus } from '~/utils/httpStatus'
import { peekShopCache, shopCacheStamp } from '~/utils/shopCache'
import { formatTokenAmountExact, lamportsToSolExact, type SupportedCurrency } from '~/composables/usePaymentApi'

const { t } = useI18n()

definePageMeta({ middleware: 'auth' })

const route = useRoute()
const shopId = computed(() => String(route.params.id ?? ''))
const productId = computed(() => String(route.params.productId ?? ''))

const api = useShopApi()

const product = ref<Product | null>(null)
const shop = ref<ShopWithProducts | null>(null)
const loading = ref(true)
const loadFailure = ref('')

const name = ref('')
const details = ref('')
const category = ref('')
const categoryOptions = ref<string[]>([])
const categoryOpen = ref(false)
const categorySuggestions = computed(() => {
  const typed = category.value.trim().toLowerCase()
  return categoryOptions.value
    .filter(name => !typed || name.toLowerCase().includes(typed))
    .slice(0, 6)
})

async function loadCategories(): Promise<void> {
  try {
    categoryOptions.value = await api.categories(shopId.value)
  } catch {
    // A list that cannot be read leaves the input a plain field, not a broken page.
    categoryOptions.value = []
  }
}

function pickCategory(name: string): void {
  category.value = name
  categoryOpen.value = false
}
/** A direct https link to a picture, drawn by each buyer's browser. */
const image = ref('')
const savingProduct = ref(false)
const productFailure = ref('')

const soldOut = ref(false)
const togglingSoldOut = ref(false)

const optionsEnabled = ref(false)
const togglingOptions = ref(false)
const optionsFailure = ref('')

/** What each variant's fields hold while it is being edited. */
const drafts = reactive<Record<string, { name: string, price: string }>>({})
const savingVariant = ref<string | null>(null)
const variantFailure = ref('')

const addOpen = ref(false)
const newVariantName = ref('')
// Nuxt UI's number inputs are typed as strings but model a number once the
// field is typed in, so a price is read through `priceText`, never `.trim()`.
const newVariantPrice = ref('')
const adding = ref(false)

const currency = computed<SupportedCurrency>(() => shop.value?.currency ?? 'sol')
const unitLabel = computed(() => currencySymbol(currency.value))

/** A stored price as the exact number the input shows. */
function priceInput(amount: number): string {
  return currency.value === 'sol'
    ? lamportsToSolExact(amount)
    : formatTokenAmountExact(amount, 6)
}

/** A price field's value as text, whether it holds a typed string or a number. */
function priceText(value: string | number | null | undefined): string {
  return value === null || value === undefined ? '' : String(value)
}

/** A typed price in the currency's base units; zero when empty or invalid. */
function typedPrice(typed: string | number | null): number {
  const text = priceText(typed)
  const value = Number(text)
  if (!text.trim() || !Number.isFinite(value) || value <= 0) return 0
  return currency.value === 'sol' ? solToLamports(value) : Math.round(value * 1_000_000)
}

const defaultVariant = computed(() =>
  product.value?.variants.find(variant => variant.is_default) ?? null
)

/** The price every empty variant field inherits, written out for the help text. */
const defaultPriceLabel = computed(() =>
  defaultVariant.value
    ? priceInCurrency(defaultVariant.value.resolved_price_lamports, currency.value)
    : ''
)

function syncDrafts(next: Product) {
  for (const variant of next.variants) {
    drafts[variant.id] = {
      name: variant.name,
      price: variant.price_lamports === null ? '' : priceInput(variant.price_lamports)
    }
  }
}

function applyProduct(next: Product) {
  product.value = next
  soldOut.value = next.sold_out ?? false
  optionsEnabled.value = next.options_enabled === true
  syncDrafts(next)
}

function openProduct(opened: Product, openedShop: ShopWithProducts) {
  shop.value = openedShop
  name.value = opened.name
  details.value = opened.details
  category.value = opened.category
  image.value = opened.image_url
  applyProduct(opened)
}

/** Draws the product the shop was last read with; `load` brings it up to date. */
function showCached() {
  const cached = peekShopCache(shopId.value).shop
  const opened = cached?.products.find(item => item.id === productId.value)
  if (!cached || !opened) return
  openProduct(opened, cached)
  loading.value = false
}

/** Whether a late read would replace something the seller typed or is saving. */
function midEdit(): boolean {
  return detailsChanged.value || addOpen.value
    || savingProduct.value || togglingSoldOut.value || togglingOptions.value
    || savingVariant.value !== null || adding.value
    || (product.value?.variants.some(changed) ?? false)
}

async function load() {
  const refreshing = !loading.value
  const stamp = shopCacheStamp(shopId.value)
  loadFailure.value = ''
  try {
    const [opened, shops] = await Promise.all([
      api.product(shopId.value, productId.value),
      api.get(shopId.value)
    ])
    if (refreshing && (midEdit() || shopCacheStamp(shopId.value) !== stamp)) return
    openProduct(opened, shops)
  } catch (error) {
    // Offline, or with the API down, the kept product still stands; a refusal,
    // such as a product deleted elsewhere, is shown.
    if (refreshing && (httpStatus(error) ?? 500) >= 500) return
    loadFailure.value = apiErrorMessage(error, t('productPage.loadFailure'))
  } finally {
    loading.value = false
  }
}

/** The product's text fields; prices belong to the variants. */
function textFields() {
  return {
    name: name.value.trim(),
    details: details.value.trim(),
    category: category.value.trim(),
    image_url: image.value.trim()
  }
}

/** Whether a detail field differs from what is stored, spaces around it aside. */
const detailsChanged = computed(() => {
  const stored = product.value
  if (!stored) return false
  const typed = textFields()
  return typed.name !== stored.name.trim()
    || typed.details !== stored.details.trim()
    || typed.category !== stored.category.trim()
    || typed.image_url !== (stored.image_url ?? '').trim()
})

const canSaveProduct = computed(() => !!name.value.trim() && detailsChanged.value)

async function toggleOptions(value: boolean) {
  if (!product.value || togglingOptions.value) return
  if (
    !value
    && product.value.variants.length > 1
    && !window.confirm(t('productPage.disableOptionsConfirm'))
  ) return
  togglingOptions.value = true
  optionsFailure.value = ''
  variantFailure.value = ''
  try {
    const updated = await api.updateProduct(shopId.value, productId.value, {
      ...textFields(),
      options_enabled: value
    })
    applyProduct(updated)
  } catch (error) {
    optionsFailure.value = apiErrorMessage(error, t('productPage.optionsFailure'))
  } finally {
    togglingOptions.value = false
  }
}

async function saveProduct() {
  if (!canSaveProduct.value || savingProduct.value) return
  savingProduct.value = true
  productFailure.value = ''
  try {
    const updated = await api.updateProduct(shopId.value, productId.value, textFields())
    applyProduct(updated)
  } catch (error) {
    productFailure.value = apiErrorMessage(error, t('productPage.saveFailure'))
  } finally {
    savingProduct.value = false
  }
}

async function toggleSoldOut(value: boolean) {
  if (!product.value || togglingSoldOut.value) return
  const previous = soldOut.value
  togglingSoldOut.value = true
  productFailure.value = ''
  try {
    const updated = await api.updateProduct(shopId.value, productId.value, {
      ...textFields(),
      sold_out: value
    })
    applyProduct(updated)
  } catch (error) {
    soldOut.value = previous
    productFailure.value = apiErrorMessage(error, t('productPage.saveFailure'))
  } finally {
    togglingSoldOut.value = false
  }
}

/** Whether a variant's draft differs from what is stored. */
function changed(variant: ProductVariant): boolean {
  const draft = drafts[variant.id]
  if (!draft) return false
  const stored = variant.price_lamports === null ? '' : priceInput(variant.price_lamports)
  return draft.name.trim() !== variant.name || priceText(draft.price) !== stored
}

function canSaveVariant(variant: ProductVariant): boolean {
  const draft = drafts[variant.id]
  if (!draft || !draft.name.trim()) return false
  // The default is what every empty price follows, so it needs one of its own.
  if (variant.is_default && !priceText(draft.price).trim()) return false
  return changed(variant)
}

async function saveVariant(variant: ProductVariant) {
  const draft = drafts[variant.id]
  if (!draft || !canSaveVariant(variant) || savingVariant.value) return
  savingVariant.value = variant.id
  variantFailure.value = ''
  try {
    const updated = await api.updateVariant(shopId.value, productId.value, variant.id, {
      name: draft.name.trim(),
      price_lamports: priceText(draft.price).trim() ? typedPrice(draft.price) : null
    })
    applyProduct(updated)
  } catch (error) {
    variantFailure.value = priceErrorMessage(error, t, t('productPage.variantFailure'))
  } finally {
    savingVariant.value = null
  }
}

async function makeDefault(variant: ProductVariant) {
  if (variant.is_default || savingVariant.value) return
  savingVariant.value = variant.id
  variantFailure.value = ''
  try {
    applyProduct(await api.setDefaultVariant(shopId.value, productId.value, variant.id))
  } catch (error) {
    variantFailure.value = apiErrorMessage(error, t('productPage.variantFailure'))
  } finally {
    savingVariant.value = null
  }
}

async function removeVariant(variant: ProductVariant) {
  const confirmed = window.confirm(t('productPage.removeConfirm', { name: variant.name }))
  if (!confirmed || savingVariant.value) return
  savingVariant.value = variant.id
  variantFailure.value = ''
  try {
    applyProduct(await api.deleteVariant(shopId.value, productId.value, variant.id))
  } catch (error) {
    variantFailure.value = apiErrorMessage(error, t('productPage.variantFailure'))
  } finally {
    savingVariant.value = null
  }
}

function openAdd() {
  newVariantName.value = ''
  newVariantPrice.value = ''
  variantFailure.value = ''
  addOpen.value = true
}

async function addVariant() {
  if (!newVariantName.value.trim() || adding.value) return
  adding.value = true
  variantFailure.value = ''
  try {
    const updated = await api.createVariant(shopId.value, productId.value, {
      name: newVariantName.value.trim(),
      price_lamports: priceText(newVariantPrice.value).trim()
        ? typedPrice(newVariantPrice.value)
        : null
    })
    applyProduct(updated)
    addOpen.value = false
  } catch (error) {
    variantFailure.value = priceErrorMessage(error, t, t('productPage.variantFailure'))
  } finally {
    adding.value = false
  }
}

showCached()

onMounted(() => {
  void load()
  void loadCategories()
})
</script>

<template>
  <UPageSection
    :title="$t('productPage.title')"
    :description="$t('productPage.description')"
  >
    <div class="mx-auto flex w-full max-w-3xl min-w-0 flex-col gap-4">
      <NuxtLink
        :to="`/shops/${shopId}?tab=shop`"
        class="flex items-center gap-1.5 text-sm font-medium text-muted underline-offset-4 hover:text-default hover:underline"
      >
        <UIcon
          name="i-lucide-arrow-left"
          class="size-4"
        />
        {{ $t('productPage.backToShop') }}
      </NuxtLink>

      <ShopsExpiredNotice />

      <UAlert
        v-if="loadFailure"
        color="error"
        variant="subtle"
        icon="i-lucide-circle-alert"
        :title="$t('productPage.loadFailureTitle')"
        :description="loadFailure"
      />

      <p
        v-else-if="loading"
        class="py-8 text-center text-sm text-muted"
      >
        {{ $t('productPage.loading') }}
      </p>

      <template v-else-if="product">
        <!-- What the product is, and how the menu files it. -->
        <UCard class="min-w-0">
          <template #header>
            <div class="flex flex-wrap items-start justify-between gap-2">
              <div>
                <h2 class="text-base font-semibold">
                  {{ $t('productPage.detailsTitle') }}
                </h2>
                <p class="text-sm text-muted">
                  {{ $t('productPage.detailsSubtitle') }}
                </p>
              </div>
              <p
                v-if="(product.rating_count ?? 0) > 0"
                class="flex shrink-0 items-center gap-1 text-xs text-muted tabular-nums"
              >
                <StarIcon class="size-3" />
                {{ $t('shopRating.summary', { average: (product.rating_average ?? 0).toFixed(1), count: product.rating_count ?? 0 }, product.rating_count ?? 0) }}
              </p>
            </div>
          </template>

          <div class="flex flex-col gap-3">
            <UFormField :label="$t('productPage.nameLabel')">
              <UInput
                v-model="name"
                class="w-full"
                :maxlength="32"
              />
            </UFormField>
            <UFormField :label="$t('productPage.categoryLabel')">
              <div class="relative">
                <UInput
                  v-model="category"
                  class="w-full"
                  :maxlength="32"
                  :placeholder="$t('productPage.categoryPlaceholder')"
                  :aria-expanded="categoryOpen"
                  aria-autocomplete="list"
                  @focus="categoryOpen = true"
                  @input="categoryOpen = true"
                  @keydown.esc="categoryOpen = false"
                />
                <!-- The shop's own headings, filtered as the seller types, like
                     search results they can pick from. -->
                <ul
                  v-if="categoryOpen && categorySuggestions.length"
                  class="absolute z-20 mt-1 w-full overflow-hidden rounded-lg border border-default bg-default shadow-lg"
                >
                  <li
                    v-for="suggestion in categorySuggestions"
                    :key="suggestion"
                  >
                    <button
                      type="button"
                      class="w-full truncate px-3 py-2 text-left text-sm hover:bg-elevated"
                      @click="pickCategory(suggestion)"
                    >
                      {{ suggestion }}
                    </button>
                  </li>
                </ul>
                <p
                  v-else-if="categoryOpen"
                  class="mt-1 text-xs text-muted"
                >
                  {{ $t('productPage.categoryNew') }}
                </p>
              </div>
            </UFormField>
            <UFormField :label="$t('productPage.detailsLabel')">
              <UInput
                v-model="details"
                class="w-full"
                :maxlength="160"
              />
            </UFormField>

            <!-- The product's picture: a link to a host of the seller's own,
                 drawn by each buyer's browser and never opened by this app. -->
            <UFormField
              :label="$t('productPage.imageLabel')"
              :help="$t('productPage.imageHelp')"
            >
              <div class="flex items-center gap-3">
                <RemoteImage
                  :src="image"
                  :name="name"
                  :seed="productId"
                  :alt="name"
                  class="size-12 shrink-0 rounded-xl"
                />
                <UInput
                  v-model="image"
                  type="url"
                  class="min-w-0 flex-1"
                  :placeholder="$t('productPage.imagePlaceholder')"
                  :maxlength="512"
                />
              </div>
            </UFormField>

            <UAlert
              v-if="productFailure"
              color="error"
              variant="subtle"
              icon="i-lucide-circle-alert"
              :title="$t('productPage.saveFailureTitle')"
              :description="productFailure"
            />

            <div class="flex items-start justify-between gap-3 rounded-md border border-default p-3">
              <div class="flex flex-col gap-1">
                <span class="text-sm font-medium">
                  {{ $t('common.soldOut') }}
                </span>
                <p class="text-xs text-muted">
                  {{ $t('productPage.soldOutHelp') }}
                </p>
              </div>
              <USwitch
                :model-value="soldOut"
                :disabled="togglingSoldOut"
                @update:model-value="toggleSoldOut"
              />
            </div>

            <UButton
              :label="$t('productPage.saveProduct')"
              icon="i-lucide-check"
              :loading="savingProduct"
              :disabled="!canSaveProduct || savingProduct"
              class="self-start"
              @click="saveProduct"
            />
          </div>
        </UCard>

        <!-- The options it is sold in, priced one at a time. -->
        <UCard class="min-w-0">
          <template #header>
            <div class="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between sm:gap-3">
              <div>
                <h2 class="text-base font-semibold">
                  {{ $t('productPage.variantsTitle') }}
                </h2>
                <p class="text-sm text-muted">
                  {{ $t('productPage.variantsSubtitle') }}
                </p>
                <p class="text-xs text-muted">
                  {{ $t('productPage.pricesIn', { currency: unitLabel }) }}
                </p>
              </div>
              <UButton
                v-if="optionsEnabled"
                :label="$t('productPage.addVariant')"
                icon="i-lucide-plus"
                size="sm"
                class="shrink-0 self-start"
                @click="openAdd"
              />
            </div>
          </template>

          <div class="flex flex-col gap-4">
            <!-- Options off: one item at one price. The price stays here so the
                 seller can change it without opening the option fields. -->
            <div class="flex items-start justify-between gap-3 rounded-md border border-default p-3">
              <div class="flex flex-col gap-1">
                <span class="text-sm font-medium">
                  {{ $t('productPage.optionsLabel') }}
                </span>
                <p class="text-xs text-muted">
                  {{ $t('productPage.optionsHelp') }}
                </p>
              </div>
              <USwitch
                :model-value="optionsEnabled"
                :disabled="togglingOptions"
                @update:model-value="toggleOptions"
              />
            </div>

            <UAlert
              v-if="optionsFailure"
              color="error"
              variant="subtle"
              icon="i-lucide-circle-alert"
              :title="$t('productPage.optionsFailureTitle')"
              :description="optionsFailure"
            />

            <div
              v-if="!optionsEnabled && defaultVariant"
              class="flex flex-col gap-3"
            >
              <div class="grid gap-3 sm:grid-cols-[10rem_auto] sm:items-end">
                <UFormField :label="$t('productPage.variantPriceLabel')">
                  <div class="flex items-center gap-2">
                    <UInput
                      v-model="drafts[defaultVariant.id]!.price"
                      type="number"
                      min="0"
                      :step="currency === 'sol' ? '0.001' : '0.01'"
                      class="min-w-0 flex-1"
                      :placeholder="defaultPriceLabel"
                    />
                    <span class="w-12 shrink-0 text-sm text-muted tabular-nums">{{ unitLabel }}</span>
                  </div>
                </UFormField>
                <UButton
                  :label="$t('productPage.saveVariant')"
                  icon="i-lucide-check"
                  size="sm"
                  :loading="savingVariant === defaultVariant.id"
                  :disabled="!canSaveVariant(defaultVariant) || !priceText(drafts[defaultVariant.id]!.price).trim()"
                  @click="saveVariant(defaultVariant)"
                />
              </div>
              <p
                v-if="!priceText(drafts[defaultVariant.id]!.price).trim()"
                class="text-xs text-warning"
              >
                {{ $t('productPage.defaultNeedsPrice') }}
              </p>
            </div>

            <template v-else-if="optionsEnabled">
              <p class="text-xs text-muted">
                {{ $t('productPage.defaultHelp', { price: defaultPriceLabel }) }}
              </p>

              <ul class="flex flex-col divide-y divide-default">
                <li
                  v-for="variant in product.variants"
                  :key="variant.id"
                  class="flex flex-col gap-3 py-3"
                >
                  <div class="grid gap-3 sm:grid-cols-[1fr_10rem_auto] sm:items-end">
                    <UFormField :label="$t('productPage.variantNameLabel')">
                      <UInput
                        v-model="drafts[variant.id]!.name"
                        class="w-full"
                        :maxlength="20"
                      />
                    </UFormField>
                    <UFormField :label="$t('productPage.variantPriceLabel')">
                      <div class="flex items-center gap-2">
                        <UInput
                          v-model="drafts[variant.id]!.price"
                          type="number"
                          min="0"
                          :step="currency === 'sol' ? '0.001' : '0.01'"
                          class="min-w-0 flex-1"
                          :placeholder="defaultPriceLabel"
                        />
                        <span class="w-12 shrink-0 text-sm text-muted tabular-nums">{{ unitLabel }}</span>
                      </div>
                    </UFormField>
                    <div class="flex items-center gap-1">
                      <UButton
                        :label="$t('productPage.saveVariant')"
                        icon="i-lucide-check"
                        size="sm"
                        :loading="savingVariant === variant.id"
                        :disabled="!canSaveVariant(variant)"
                        @click="saveVariant(variant)"
                      />
                    </div>
                  </div>

                  <div class="flex flex-wrap items-center gap-2">
                    <UBadge
                      v-if="variant.is_default"
                      color="primary"
                      variant="subtle"
                      size="sm"
                    >
                      {{ $t('productPage.defaultBadge') }}
                    </UBadge>
                    <UButton
                      v-else
                      :label="$t('productPage.makeDefault')"
                      icon="i-lucide-star"
                      color="neutral"
                      variant="ghost"
                      size="xs"
                      :disabled="variant.price_lamports === null || savingVariant !== null"
                      :title="$t('productPage.makeDefaultHelp')"
                      @click="makeDefault(variant)"
                    />
                    <span class="text-xs text-muted tabular-nums">
                      {{ $t('productPage.charges', {
                        price: priceInCurrency(variant.resolved_price_lamports, currency)
                      }) }}
                    </span>
                    <UButton
                      :label="$t('productPage.removeVariant')"
                      icon="i-lucide-trash-2"
                      color="error"
                      variant="ghost"
                      size="xs"
                      class="ms-auto"
                      :disabled="product.variants.length <= 1 || savingVariant !== null"
                      @click="removeVariant(variant)"
                    />
                  </div>

                  <p
                    v-if="variant.is_default && !priceText(drafts[variant.id]!.price).trim()"
                    class="text-xs text-warning"
                  >
                    {{ $t('productPage.defaultNeedsPrice') }}
                  </p>
                  <p
                    v-else-if="!variant.is_default && !priceText(drafts[variant.id]!.price).trim()"
                    class="text-xs text-muted"
                  >
                    {{ $t('productPage.inherits', { price: defaultPriceLabel }) }}
                  </p>
                </li>
              </ul>

              <UAlert
                v-if="variantFailure"
                color="error"
                variant="subtle"
                icon="i-lucide-circle-alert"
                :title="$t('productPage.variantFailureTitle')"
                :description="variantFailure"
              />
            </template>
          </div>
        </UCard>
      </template>
    </div>

    <UModal
      v-model:open="addOpen"
      :title="$t('productPage.addVariantTitle')"
    >
      <template #body>
        <div class="flex flex-col gap-3">
          <UFormField :label="$t('productPage.variantNameLabel')">
            <UInput
              v-model="newVariantName"
              class="w-full"
              :maxlength="20"
              :placeholder="$t('productPage.variantNamePlaceholder')"
            />
          </UFormField>
          <UFormField
            :label="$t('productPage.variantPriceLabel')"
            :help="$t('productPage.inherits', { price: defaultPriceLabel })"
          >
            <div class="flex items-center gap-2">
              <UInput
                v-model="newVariantPrice"
                type="number"
                min="0"
                :step="currency === 'sol' ? '0.001' : '0.01'"
                class="min-w-0 flex-1"
                :placeholder="defaultPriceLabel"
              />
              <span class="w-12 shrink-0 text-sm text-muted tabular-nums">{{ unitLabel }}</span>
            </div>
          </UFormField>

          <UAlert
            v-if="variantFailure"
            color="error"
            variant="subtle"
            icon="i-lucide-circle-alert"
            :title="$t('productPage.variantFailureTitle')"
            :description="variantFailure"
          />
        </div>
      </template>

      <template #footer>
        <div class="flex w-full items-center justify-end gap-2">
          <UButton
            :label="$t('common.cancel')"
            color="neutral"
            variant="ghost"
            @click="addOpen = false"
          />
          <UButton
            :label="$t('productPage.addVariant')"
            icon="i-lucide-plus"
            :loading="adding"
            :disabled="!newVariantName.trim()"
            @click="addVariant"
          />
        </div>
      </template>
    </UModal>
  </UPageSection>
</template>
