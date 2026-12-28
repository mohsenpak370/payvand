<script setup lang="ts">
import type { ReusableLink } from '~/composables/usePaymentApi'
import { reusableLinksKey } from '~/composables/usePaymentApi'
import { accountCacheStamp, peekAccountCache } from '~/utils/accountCache'
import { CODE_SIZE } from '~/composables/useSellPaymentResult'
import { printQrSheet, qrFileName, qrSheetHtml, savePng } from '~/utils/qrSheet'

// The permanent codes this shop keeps: the ones printed once and left on a
// counter. Listed here so one can be printed again — a code that is reprinted
// is the same code, while making a second one would charge the same price at a
// different address and leave two of them in circulation.
const props = defineProps<{ shopId: string }>()

const { t } = useI18n()
const api = usePaymentApi()

// The last list at once; `load` brings it up to date.
const cacheKey = reusableLinksKey(props.shopId)
const kept = peekAccountCache<ReusableLink[]>(cacheKey)
const links = ref<ReusableLink[]>(kept ?? [])
const loading = ref(!kept)
const failure = ref('')
const open = ref(false)
const deletingId = ref('')
const deleteFailure = ref('')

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
  return priceInCurrency(link.amount, link.currency)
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

async function removeLink(link: ReusableLink) {
  const confirmed = window.confirm(
    t('shopPermanentCodes.deleteConfirm', { name: nameOf(link) })
  )
  if (!confirmed) return
  deletingId.value = link.id
  deleteFailure.value = ''
  try {
    await api.deleteReusableLink(link.id)
    links.value = links.value.filter(item => item.id !== link.id)
  } catch (error) {
    deleteFailure.value = apiErrorMessage(error, t('shopPermanentCodes.deleteError'))
  } finally {
    deletingId.value = ''
  }
}

async function load() {
  const refreshing = !loading.value
  const stamp = accountCacheStamp(cacheKey)
  failure.value = ''
  try {
    const fresh = await api.listReusableLinks(props.shopId)
    // A code deleted while this read was out must not come back.
    if (refreshing && accountCacheStamp(cacheKey) !== stamp) return
    links.value = fresh
  } catch (error) {
    // Offline, the kept codes still print.
    if (refreshing && peekAccountCache(cacheKey)) return
    failure.value = apiErrorMessage(error, t('shopPermanentCodes.loadError'))
  } finally {
    loading.value = false
  }
}

onMounted(load)
</script>

<template>
  <div>
    <button
      type="button"
      class="flex w-full items-start justify-between gap-3 text-left"
      :aria-expanded="open"
      @click="open = !open"
    >
      <span class="min-w-0">
        <span class="block text-base font-semibold">
          {{ $t('shopPermanentCodes.title') }}
        </span>
        <span class="block text-xs text-muted">
          {{ $t('shopPermanentCodes.subtitle') }}
        </span>
      </span>
      <UIcon
        name="i-lucide-chevron-down"
        class="mt-0.5 size-4 shrink-0 text-muted transition-transform"
        :class="{ 'rotate-180': open }"
        aria-hidden="true"
      />
    </button>

    <div
      v-show="open"
      class="mt-3 flex flex-col gap-3"
    >
      <UAlert
        v-if="deleteFailure"
        color="error"
        variant="subtle"
        icon="i-lucide-circle-alert"
        :title="$t('shopPermanentCodes.deleteError')"
        :description="deleteFailure"
      />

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
            <UButton
              :label="$t('shopPermanentCodes.delete')"
              icon="i-lucide-trash-2"
              size="xs"
              color="error"
              variant="ghost"
              :loading="deletingId === link.id"
              :disabled="deletingId !== '' && deletingId !== link.id"
              @click="removeLink(link)"
            />
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
