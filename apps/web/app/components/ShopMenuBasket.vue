<script setup lang="ts">
// The shopping cart: every line the buyer picked, the quantity controls to
// edit them, an optional discount code, the currency they pay in when the shop
// accepts more than one, and the final price. Paying is the one primary button.
import type { SupportedCurrency } from '~/composables/usePaymentApi'
import { currencySymbol, discountedLamports } from '~/composables/usePaymentApi'
import { cartDisplayTotals, cartTotal, priceInCurrency, variantLabel } from '~/composables/useShop'
import type { AppliedDiscount, CartLine, ShopQuote } from '~/composables/useShop'
import { MAX_BASKET_LINES } from '~/composables/useShopBasket'

const props = defineProps<{
  lines: CartLine[]
  /** The currency the menu prices are in. */
  currency: SupportedCurrency
  /** Every currency the shop accepts a payment in. */
  acceptedCurrencies: SupportedCurrency[]
  /** The currency the buyer chose to pay in. */
  selectedCurrency: SupportedCurrency
  /** The API's latest price for the cart, or null while none has arrived. */
  quote: ShopQuote | null
  quoteBusy: boolean
  quoteError: string
  /** The applied code, shown even while the next quote is loading. */
  discount: AppliedDiscount | null
  discountInput: string
  discountBusy: boolean
  discountError: string
  full: boolean
  creating: boolean
  /** Why the last attempt to make an invoice failed, if it did. */
  failure: string
}>()

const emit = defineEmits<{
  'change': [variantId: string, delta: number]
  'remove': [variantId: string]
  'clear': []
  'pay': []
  'applyDiscount': [code: string]
  'removeDiscount': []
  'update:selectedCurrency': [currency: SupportedCurrency]
  'update:discountInput': [value: string]
}>()

const codeInput = computed({
  get: () => props.discountInput,
  set: (value: string | number | undefined) => emit('update:discountInput', String(value ?? ''))
})

/** The cart total in the shop's own currency, before any quote arrives. */
const rawTotal = computed(() => cartTotal(props.lines))

/** The selected payment currency's row from the quote, when it has arrived. */
const option = computed(() =>
  props.quote?.options.find(item => item.currency === props.selectedCurrency) ?? null
)

/** Prices fall back to the menu's currency until the quote answers. */
const shownCurrency = computed<SupportedCurrency>(() =>
  option.value ? props.selectedCurrency : props.currency
)

const subtotal = computed(() => option.value?.subtotal ?? rawTotal.value)
const total = computed(() => {
  if (option.value) return option.value.total
  if (!props.discount) return rawTotal.value
  if (props.discount.percent_off === 0) {
    return Math.max(1, rawTotal.value - (props.discount.amount_off ?? 0))
  }
  const afterPercent = discountedLamports(rawTotal.value, props.discount.percent_off)
  if (props.discount.max_discount) {
    return Math.max(subtotal.value - props.discount.max_discount, afterPercent)
  }
  return afterPercent
})
const shownTotals = computed(() =>
  cartDisplayTotals(subtotal.value, total.value, shownCurrency.value)
)

const { t } = useI18n()
function discountLabel(discount: AppliedDiscount): string {
  if (discount.percent_off === 0) {
    return t('shopMenu.discountFixedOff', {
      amount: priceInCurrency(discount.amount_off ?? 0, props.currency)
    })
  }
  if (discount.max_discount) {
    return t('shopMenu.discountOffCap', {
      percent: discount.percent_off,
      amount: priceInCurrency(discount.max_discount, props.currency)
    })
  }
  return t('shopMenu.discountOff', { percent: discount.percent_off })
}

function submitDiscount() {
  const code = props.discountInput.trim()
  if (!code || props.discountBusy) return
  emit('applyDiscount', code)
}
</script>

<template>
  <div class="flex flex-col gap-4 rounded-2xl border border-default bg-default p-4 shadow-md">
    <div class="flex items-center justify-between gap-2">
      <h2 class="flex items-center gap-1.5 text-sm font-semibold">
        <UIcon
          name="i-lucide-shopping-cart"
          class="size-4"
          aria-hidden="true"
        />
        {{ $t('shopMenu.cartTitle') }}
      </h2>
      <UBadge
        v-if="lines.length"
        color="neutral"
        variant="subtle"
        size="sm"
      >
        {{ $t('shopMenu.items', { count: lines.length }) }}
      </UBadge>
    </div>

    <div
      v-if="!lines.length"
      class="flex flex-col items-center gap-1 rounded-xl border border-dashed border-default px-3 py-5 text-center"
    >
      <UIcon
        name="i-lucide-shopping-cart"
        class="size-5 text-muted"
        aria-hidden="true"
      />
      <p class="text-sm font-medium">
        {{ $t('shopMenu.cartEmpty') }}
      </p>
      <p class="text-xs text-muted">
        {{ $t('shopMenu.cartEmptyHint') }}
      </p>
    </div>

    <template v-else>
      <ul class="flex flex-col divide-y divide-default">
        <li
          v-for="line in lines"
          :key="line.variant.id"
          class="flex items-start justify-between gap-2 py-2.5 first:pt-0 last:pb-0"
        >
          <div class="min-w-0 flex-1">
            <p class="text-sm font-medium break-words">
              {{ variantLabel(line.product, line.variant) }}
            </p>
            <p class="text-xs text-muted tabular-nums">
              {{ priceInCurrency(line.variant.resolved_price_lamports, currency) }}
            </p>
          </div>

          <div class="flex shrink-0 items-center gap-1">
            <UButton
              icon="i-lucide-minus"
              color="neutral"
              variant="outline"
              size="xs"
              square
              :aria-label="$t('productPicker.decreaseAria', { name: variantLabel(line.product, line.variant) })"
              @click="emit('change', line.variant.id, -1)"
            />
            <span class="w-5 text-center text-sm tabular-nums">{{ line.quantity }}</span>
            <UButton
              icon="i-lucide-plus"
              color="neutral"
              variant="outline"
              size="xs"
              square
              :aria-label="$t('productPicker.increaseAria', { name: variantLabel(line.product, line.variant) })"
              @click="emit('change', line.variant.id, 1)"
            />
            <UButton
              icon="i-lucide-trash-2"
              color="neutral"
              variant="ghost"
              size="xs"
              square
              :aria-label="$t('shopMenu.removeItem', { name: variantLabel(line.product, line.variant) })"
              :title="$t('shopMenu.removeItem', { name: variantLabel(line.product, line.variant) })"
              @click="emit('remove', line.variant.id)"
            />
          </div>
        </li>
      </ul>

      <!-- When the shop accepts more than one currency, the buyer picks the
           one they pay with here, before the invoice is made. -->
      <div
        v-if="acceptedCurrencies.length > 1"
        class="flex flex-col gap-1.5"
      >
        <span class="text-xs font-medium text-muted uppercase tracking-wide">
          {{ $t('shopMenu.payIn') }}
        </span>
        <div class="flex flex-wrap gap-2">
          <UButton
            v-for="accepted in acceptedCurrencies"
            :key="accepted"
            :label="currencySymbol(accepted)"
            size="sm"
            :color="selectedCurrency === accepted ? 'primary' : 'neutral'"
            :variant="selectedCurrency === accepted ? 'solid' : 'outline'"
            :aria-pressed="selectedCurrency === accepted"
            @click="emit('update:selectedCurrency', accepted)"
          />
        </div>
      </div>

      <!-- Discount code: one from the shop owner's list, priced by the API. -->
      <div class="flex flex-col gap-1.5">
        <div
          v-if="discount"
          class="flex items-center justify-between gap-2 rounded-lg bg-elevated px-2.5 py-1.5 text-sm"
        >
          <span class="flex min-w-0 items-center gap-1.5">
            <UIcon
              name="i-lucide-tag"
              class="size-3.5 shrink-0"
              aria-hidden="true"
            />
            <span class="truncate font-medium">{{ discount.code }}</span>
            <span class="shrink-0 text-muted">
              · {{ discountLabel(discount) }}
            </span>
          </span>
          <UButton
            :label="$t('shopMenu.removeDiscount')"
            size="xs"
            color="neutral"
            variant="ghost"
            class="shrink-0"
            @click="emit('removeDiscount')"
          />
        </div>
        <form
          v-else
          class="flex items-center gap-2"
          @submit.prevent="submitDiscount"
        >
          <UInput
            v-model="codeInput"
            :maxlength="32"
            :placeholder="$t('shopMenu.discountPlaceholder')"
            :aria-label="$t('shopMenu.discountPlaceholder')"
            :disabled="discountBusy"
            class="min-w-0 flex-1"
            spellcheck="false"
            autocomplete="off"
          />
          <UButton
            type="submit"
            :label="$t('shopMenu.applyDiscount')"
            color="neutral"
            variant="outline"
            :loading="discountBusy"
            :disabled="!codeInput.trim() || discountBusy"
            class="shrink-0"
          />
        </form>
        <p
          v-if="discountError"
          class="text-xs text-error"
        >
          {{ discountError }}
        </p>
      </div>

      <dl class="flex flex-col gap-1 border-t border-default pt-3 text-sm">
        <div class="flex items-baseline justify-between gap-3">
          <dt class="text-muted">
            {{ $t('shopMenu.subtotal') }}
          </dt>
          <dd class="flex items-center gap-1.5 tabular-nums">
            <UIcon
              v-if="quoteBusy"
              name="i-lucide-loader-circle"
              class="size-3.5 animate-spin text-muted"
              aria-hidden="true"
            />
            {{ shownTotals.subtotal }}
          </dd>
        </div>
        <div
          v-if="discount"
          class="flex items-baseline justify-between gap-3"
        >
          <dt class="text-muted">
            {{ $t('shopMenu.discount') }}
          </dt>
          <dd class="text-success tabular-nums">
            {{ shownTotals.saved }}
          </dd>
        </div>
        <div class="flex items-baseline justify-between gap-3 text-base font-semibold">
          <dt>{{ $t('shopMenu.total') }}</dt>
          <dd class="tabular-nums">
            {{ shownTotals.total }}
          </dd>
        </div>
      </dl>

      <p
        v-if="quoteError"
        class="text-xs text-error"
      >
        {{ quoteError }}
      </p>

      <p
        v-if="full"
        class="text-xs text-muted"
      >
        {{ $t('shopMenu.lineLimit', { max: MAX_BASKET_LINES }) }}
      </p>
    </template>

    <UAlert
      v-if="failure"
      color="error"
      variant="subtle"
      icon="i-lucide-circle-alert"
      :title="$t('shopMenu.payFailureTitle')"
      :description="failure"
    />

    <div class="flex items-center gap-2">
      <UButton
        :label="$t('shopMenu.pay')"
        icon="i-lucide-qr-code"
        block
        size="lg"
        :loading="creating"
        :disabled="!lines.length || creating"
        @click="emit('pay')"
      />
      <UButton
        v-if="lines.length"
        :label="$t('shopMenu.clear')"
        color="neutral"
        variant="ghost"
        @click="emit('clear')"
      />
    </div>
  </div>
</template>
