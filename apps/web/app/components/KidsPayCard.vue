<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import type { KidsCurrency } from '#shared/kids'
import { formatPriceAmount } from '~/composables/usePaymentApi'
import { useKidsMode } from '~/composables/useKidsMode'
import { kidsRefusalCode, useKidsPayment, type KidsRefusalCode } from '~/composables/useKidsPayment'
import type { KidsInvoice } from '~/utils/kidsInvoice'
import type { KidsWallet } from '~/utils/kidsWallet'

/** "Pay": scan a code or arrive with its link, look at it, confirm once. */
const props = defineProps<{
  wallet: KidsWallet
  currency: KidsCurrency
  /** The link this page was opened with, or empty to use the camera. */
  link: string
}>()
const emit = defineEmits<{ paid: [], reset: [] }>()

const { read, pay } = useKidsPayment()
const { completeLab } = useKidsMode()

const invoice = ref<KidsInvoice | null>(null)
const checking = ref(false)
const paying = ref(false)
const paid = ref(false)
const failure = ref<KidsRefusalCode | null>(null)

const amount = computed(() => invoice.value
  ? `${formatPriceAmount(invoice.value.amount, 6)} ${invoice.value.currency.toUpperCase()}`
  : '')
const own = computed(() => invoice.value?.seller === props.wallet.address)
const seller = computed(() => {
  const address = invoice.value?.seller ?? ''
  return `${address.slice(0, 4)}…${address.slice(-4)}`
})

/** The camera keeps reading, so one code is checked at a time. */
async function open(text: string) {
  if (checking.value || invoice.value) return
  checking.value = true
  failure.value = null
  try {
    invoice.value = await read(text, props.currency)
  } catch (cause) {
    failure.value = kidsRefusalCode(cause)
  } finally {
    checking.value = false
  }
}

async function confirm() {
  if (!invoice.value || paying.value || paid.value) return
  paying.value = true
  failure.value = null
  try {
    await pay(props.wallet, invoice.value)
    paid.value = true
    // Here and not in the page: the child may have left it while this was paying.
    completeLab('first-payment', 'payment-paid')
    emit('paid')
  } catch (cause) {
    failure.value = kidsRefusalCode(cause)
  } finally {
    paying.value = false
  }
}

function reset() {
  invoice.value = null
  paid.value = false
  failure.value = null
  emit('reset')
}

onMounted(() => {
  if (props.link) void open(props.link)
})
</script>

<template>
  <UCard>
    <div class="flex flex-col gap-5">
      <h2 class="text-xl font-bold">
        {{ $t('kids.pay.title') }}
      </h2>

      <template v-if="paid">
        <p
          role="status"
          class="text-success text-2xl font-bold"
        >
          ✅ {{ $t('kids.paid', { amount }) }}
        </p>
        <p class="text-muted">
          {{ $t('kids.pay.receipt') }}
        </p>
        <UButton
          size="xl"
          block
          :label="$t('kids.pay.another')"
          @click="reset"
        />
      </template>

      <template v-else-if="invoice">
        <p class="text-lg">
          {{ $t('kids.pay.check') }}
        </p>
        <p class="text-center text-4xl font-bold tabular-nums">
          {{ amount }}
        </p>
        <p class="text-muted text-center">
          <template v-if="own">
            {{ $t('kids.pay.own') }}
          </template>
          <template v-else>
            {{ $t('kids.pay.to') }}
            <span
              dir="ltr"
              class="font-mono"
            >{{ seller }}</span>
          </template>
        </p>
        <UButton
          size="xl"
          block
          icon="i-lucide-send"
          :loading="paying"
          :label="paying ? $t('kids.pay.paying') : $t('kids.pay.confirm', { amount })"
          @click="confirm"
        />
        <UButton
          size="xl"
          block
          color="neutral"
          variant="outline"
          :disabled="paying"
          :label="$t('kids.pay.cancel')"
          @click="reset"
        />
      </template>

      <template v-else-if="!link">
        <p class="text-lg">
          {{ $t('kids.pay.scan') }}
        </p>
        <QrScanner @decoded="open" />
      </template>

      <UButton
        v-else-if="failure"
        size="xl"
        block
        icon="i-lucide-scan-line"
        :label="$t('kids.pay.another')"
        @click="reset"
      />

      <div aria-live="polite">
        <UAlert
          v-if="failure"
          color="warning"
          variant="subtle"
          icon="i-lucide-lightbulb"
          :title="$t(`kids.errors.${failure}`)"
        />
      </div>
    </div>
  </UCard>
</template>
