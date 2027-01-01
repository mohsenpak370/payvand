<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue'
import type { Address } from '@vue-solana/nuxt/kit'
import type { KidsCurrency } from '#shared/kids'
import { formatPriceAmount } from '~/composables/usePaymentApi'
import { kidsRefusalCode, useKidsPayment, type KidsRefusalCode } from '~/composables/useKidsPayment'
import { useKidsMode } from '~/composables/useKidsMode'
import { kidsInvoicePath } from '~/utils/kidsInvoice'
import KidsCopyButton from './KidsCopyButton.vue'

/** "Ask for money": an amount, its code to scan, and Paid once it is on chain. */
const props = defineProps<{ wallet: Address, currency: KidsCurrency }>()
const emit = defineEmits<{ paid: [], payHere: [path: string] }>()

const { ask, waitUntilPaid } = useKidsPayment()
const { completeLab } = useKidsMode()

/** Whole coins, small next to the 10 a child starts with. */
const AMOUNTS = [1, 2, 5] as const
const amount = ref<number>(AMOUNTS[0])
const making = ref(false)
const failure = ref<KidsRefusalCode | null>(null)
const path = ref('')
const paid = ref(false)
const link = computed(() => `${window.location.origin}${path.value}`)
let watching: AbortController | undefined

const label = (coins: number) => `${formatPriceAmount(coins * 1_000_000, 6)} ${props.currency.toUpperCase()}`

async function make() {
  if (making.value) return
  making.value = true
  failure.value = null
  const mine = new AbortController()
  watching = mine
  try {
    const invoice = await ask(props.wallet, props.currency, amount.value * 1_000_000)
    if (mine.signal.aborted) return
    path.value = kidsInvoicePath(invoice)
    completeLab('payment-created')
    void waitUntilPaid(invoice, { signal: mine.signal }).then((done) => {
      if (!done) return
      paid.value = true
      completeLab('first-payment', 'payment-received')
      emit('paid')
    })
  } catch (cause) {
    failure.value = kidsRefusalCode(cause)
  } finally {
    making.value = false
  }
}

function again() {
  watching?.abort()
  path.value = ''
  paid.value = false
}

onBeforeUnmount(() => watching?.abort())
</script>

<template>
  <UCard>
    <div class="flex flex-col gap-5">
      <h2 class="text-xl font-bold">
        {{ $t('kids.ask.title') }}
      </h2>

      <template v-if="paid">
        <p
          role="status"
          class="text-success text-2xl font-bold"
        >
          ✅ {{ $t('kids.paid', { amount: label(amount) }) }}
        </p>
        <p class="text-muted">
          {{ $t('kids.ask.feeNote') }}
        </p>
        <UButton
          size="xl"
          block
          :label="$t('kids.ask.again')"
          @click="again"
        />
      </template>

      <template v-else-if="path">
        <p class="text-lg">
          {{ $t('kids.ask.show', { amount: label(amount) }) }}
        </p>
        <PaymentQr
          :url="path"
          :size="320"
        />
        <p
          role="status"
          class="text-muted flex items-center justify-center gap-2"
        >
          <UIcon
            name="i-lucide-loader-circle"
            class="size-5 animate-spin"
          />
          {{ $t('kids.ask.waiting') }}
        </p>
        <KidsCopyButton
          color="neutral"
          variant="outline"
          :value="link"
          :label="$t('kids.ask.copy')"
        />
        <div class="flex flex-col gap-2">
          <p class="text-muted text-sm">
            {{ $t('kids.ask.alone') }}
          </p>
          <UButton
            size="xl"
            block
            color="neutral"
            variant="outline"
            icon="i-lucide-hand-coins"
            :label="$t('kids.ask.payHere')"
            @click="emit('payHere', path)"
          />
        </div>
        <UButton
          color="neutral"
          variant="link"
          :label="$t('kids.ask.again')"
          @click="again"
        />
      </template>

      <template v-else>
        <fieldset>
          <legend class="text-lg">
            {{ $t('kids.ask.howMuch') }}
          </legend>
          <div class="mt-3 grid grid-cols-3 gap-2">
            <UButton
              v-for="coins in AMOUNTS"
              :key="coins"
              size="xl"
              block
              :color="amount === coins ? 'primary' : 'neutral'"
              :variant="amount === coins ? 'solid' : 'outline'"
              :aria-pressed="amount === coins"
              :disabled="making"
              :label="label(coins)"
              @click="amount = coins"
            />
          </div>
        </fieldset>
        <UButton
          size="xl"
          block
          icon="i-lucide-qr-code"
          :loading="making"
          :label="$t('kids.ask.make')"
          @click="make"
        />
      </template>

      <UAlert
        v-if="failure"
        color="warning"
        variant="subtle"
        icon="i-lucide-lightbulb"
        :title="$t(`kids.errors.${failure}`)"
      />
    </div>
  </UCard>
</template>
