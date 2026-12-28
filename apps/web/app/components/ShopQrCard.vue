<script setup lang="ts">
import type { Shop } from '~/composables/useShop'
import { CODE_SIZE } from '~/composables/useSellPaymentResult'
import { peekShopCache } from '~/utils/shopCache'
import { printQrSheet, qrFileName, qrSheetHtml, savePng } from '~/utils/qrSheet'

// The shop's own doorway: one code, printed once, that opens the customer's
// menu. Scanning it needs no account — the buyer picks from the menu and pays
// themselves — so it is the code a shop puts on a counter or a window.
//
// The saved image is the code alone, mark included; the PDF is the sheet a
// print shop takes, with the shop's name and its own words above the code.
const props = defineProps<{ shopId: string }>()

const { t } = useI18n()
const api = useShopApi()

const shop = ref<Shop | null>(peekShopCache(props.shopId).shop ?? null)
const svg = ref<string | null>(null)

const path = computed(() => `/s/${props.shopId}`)
const name = computed(() => shop.value?.name || t('shopQr.fallbackName'))

onMounted(async () => {
  try {
    shop.value = await api.get(props.shopId)
  } catch {
    // The code and its address read the same without the name; the header
    // falls back rather than taking the card away.
  }
})

/** The finished SVG `PaymentQr` drew, mark included. */
function keepQr(el: unknown) {
  const drawn = (el as { svg?: string | null } | null)?.svg
  if (drawn && drawn !== svg.value) svg.value = drawn
}

function saveImage() {
  if (!svg.value) return
  void savePng(svg.value, qrFileName(name.value, 'png'))
}

function savePdf() {
  if (!svg.value) return
  printQrSheet(
    qrSheetHtml({
      svg: svg.value,
      title: name.value,
      name: name.value,
      description: shop.value?.description || undefined,
      note: t('shopQr.scanNote'),
      // One poster, for a window or a counter: the dark sheet is the brand's,
      // while the priced counter codes print on white.
      theme: 'dark'
    }),
    name.value
  )
}
</script>

<template>
  <UCard>
    <template #header>
      <div class="flex flex-wrap items-center justify-between gap-2">
        <h2 class="text-base font-semibold whitespace-nowrap">
          {{ $t('shopQr.title') }}
        </h2>
        <p class="text-xs text-muted">
          {{ $t('shopQr.subtitle') }}
        </p>
      </div>
    </template>

    <div class="flex flex-col items-center gap-3 sm:flex-row sm:items-start">
      <!-- Drawn at scanner size; the frame only makes the preview small, the
           file it saves is still full size. -->
      <div class="w-40 max-w-full shrink-0">
        <PaymentQr
          :ref="keepQr"
          :url="path"
          :size="CODE_SIZE"
        />
      </div>

      <div class="flex min-w-0 flex-col gap-2 self-stretch">
        <p class="text-sm font-medium break-words">
          {{ name }}
        </p>
        <p
          v-if="shop?.description"
          class="text-xs text-muted break-words"
        >
          {{ shop.description }}
        </p>
        <p class="text-xs text-muted break-all">
          {{ path }}
        </p>

        <div class="mt-auto flex flex-wrap items-center gap-1.5">
          <UButton
            :label="$t('shopQr.saveImage')"
            icon="i-lucide-qr-code"
            size="xs"
            color="neutral"
            variant="ghost"
            :disabled="!svg"
            @click="saveImage"
          />
          <UButton
            :label="$t('shopQr.savePdf')"
            icon="i-lucide-file-down"
            size="xs"
            color="neutral"
            variant="ghost"
            :disabled="!svg || !shop"
            @click="savePdf"
          />
          <UButton
            :to="path"
            target="_blank"
            :label="$t('shopQr.open')"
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
