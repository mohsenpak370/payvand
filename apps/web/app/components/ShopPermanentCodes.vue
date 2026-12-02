<script setup lang="ts">
import type { ReusableLink } from '~/composables/usePaymentApi'
import { CODE_SIZE } from '~/composables/useSellPaymentResult'
import { printQrSheet, qrFileName, qrSheetHtml, savePng } from '~/utils/qrSheet'

// The permanent codes this shop keeps: the ones printed once and left on a
// counter. Listed here so one can be printed again — a code that is reprinted
// is the same code, while making a second one would charge the same price at a
// different address and leave two of them in circulation.
const props = defineProps<{ shopId: string }>()

const { t } = useI18n()
const api = usePaymentApi()

const links = ref<ReusableLink[]>([])
const loading = ref(true)
const failure = ref('')

/*
 * The code each row has drawn, keyed by that row. `PaymentQr` exposes the
 * finished, self-contained SVG it drew, mark included, so what is saved and
 * printed is exactly the code beside it. A ref callback sees the exposure only
 * once the code exists, and updates nothing when it is already the same string —
 * otherwise the write would re-render the rows that wrote it.
 */
const drawn = ref<Record<string, string>>({})

function keepQr(link: ReusableLink, el: unknown) {
  const svg = (el as { svg?: string | null } | null)?.svg
  if (!svg || drawn.value[link.id] === svg) return
  drawn.value = { ...drawn.value, [link.id]: svg }
}

function nameOf(link: ReusableLink) {
  return link.name || t('shopPermanentCodes.fallbackLabel')
}

function priceOf(link: ReusableLink) {
  return link.currency === 'sol'
    ? `${lamportsToSol(link.amount)} SOL`
    : `${formatTokenAmount(link.amount, currencyDecimals(link.currency))} ${currencySymbol(link.currency)}`
}

function saveQr(link: ReusableLink) {
  const svg = drawn.value[link.id]
  if (!svg) return
  void savePng(svg, qrFileName(nameOf(link), 'png'))
}

function printQr(link: ReusableLink) {
  const svg = drawn.value[link.id]
  if (!svg) return
  printQrSheet(
    qrSheetHtml({
      svg,
      title: nameOf(link),
      name: link.name,
      price: priceOf(link),
      note: t('sell.reusableNote')
    }),
    nameOf(link)
  )
}

async function load() {
  loading.value = true
  failure.value = ''
  try {
    links.value = await api.listReusableLinks(props.shopId)
  } catch (error) {
    failure.value = apiErrorMessage(error, t('shopPermanentCodes.loadError'))
  } finally {
    loading.value = false
  }
}

onMounted(load)
</script>

<template>
  <UCard>
    <template #header>
      <div class="flex flex-wrap items-center justify-between gap-2">
        <h2 class="text-base font-semibold whitespace-nowrap">
          {{ $t('shopPermanentCodes.title') }}
        </h2>
        <p class="text-xs text-muted">
          {{ $t('shopPermanentCodes.subtitle') }}
        </p>
      </div>
    </template>

    <p
      v-if="loading"
      class="text-sm text-muted"
    >
      {{ $t('shopPermanentCodes.loading') }}
    </p>

    <UAlert
      v-else-if="failure"
      color="error"
      variant="subtle"
      icon="i-lucide-circle-alert"
      :title="$t('shopPermanentCodes.loadError')"
      :description="failure"
    />

    <p
      v-else-if="!links.length"
      class="text-sm text-muted"
    >
      {{ $t('shopPermanentCodes.empty') }}
    </p>

    <div
      v-else
      class="grid gap-3 sm:grid-cols-2"
    >
      <div
        v-for="link in links"
        :key="link.id"
        class="flex flex-col items-center gap-2 rounded-xl border border-default p-3"
      >
        <!-- Drawn at the size scanners need; the small frame only makes the
             thumbnail small, the file it saves is still full size. -->
        <div class="w-28 max-w-full">
          <PaymentQr
            :ref="(el) => keepQr(link, el)"
            :url="link.path"
            :size="CODE_SIZE"
          />
        </div>

        <div class="w-full min-w-0 text-center">
          <p class="truncate text-sm font-medium">
            {{ nameOf(link) }}
          </p>
          <p class="text-xs text-muted tabular-nums">
            {{ priceOf(link) }}
          </p>
        </div>

        <div class="flex flex-wrap items-center justify-center gap-1.5">
          <UButton
            :label="$t('sell.saveQr')"
            icon="i-lucide-qr-code"
            size="xs"
            color="neutral"
            variant="ghost"
            :disabled="!drawn[link.id]"
            @click="saveQr(link)"
          />
          <UButton
            :label="$t('sell.savePdf')"
            icon="i-lucide-file-down"
            size="xs"
            color="neutral"
            variant="ghost"
            :disabled="!drawn[link.id]"
            @click="printQr(link)"
          />
          <UButton
            :to="link.path"
            :label="$t('shopPermanentCodes.open')"
            icon="i-lucide-external-link"
            size="xs"
            color="neutral"
            variant="soft"
          />
        </div>
      </div>
    </div>
  </UCard>
</template>
