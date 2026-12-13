<script setup lang="ts">
import type { FiatCurrency } from '~/composables/useFiat'

const { t, locale, locales, setLocale } = useI18n()

// Reactive: this is the page where the language changes, so the tab title has
// to follow the switch without a navigation.
useSeoMeta({ title: computed(() => t('settings.metaTitle')) })
definePageMeta({ middleware: 'auth' })

// The language of the interface itself. `setLocale` writes the cookie that
// keeps the choice after a reload, and the direction on <html> follows the
// locale, so Persian lays the whole app out right to left. Payment links carry
// no locale, so switching never breaks one that has been shared or printed.
type LocaleCode = Parameters<typeof setLocale>[0]
const languageChoice = computed<LocaleCode>({
  get: () => locale.value as LocaleCode,
  set: next => setLocale(next)
})
const languageItems = computed(() => locales.value.map(entry => ({
  label: entry.name ?? entry.code,
  value: entry.code
})))

// The money prices are shown in. Charges stay in SOL; this only changes the
// hint next to them, everywhere in the app.
const { currency, setCurrency } = useCurrencyPreference()
const rates = useSolRates()
const currencyChoice = computed({
  get: () => currency.value,
  set: (next: FiatCurrency) => setCurrency(next)
})
// The labels are copy, so they come from the locale; the values are the API's
// own currency codes.
const currencyItems = computed(() => FIAT_CURRENCIES.map(code => ({
  label: t(`fiat.${code}`),
  value: code
})))
const rateHint = computed(() => {
  const rate = rates.value?.[currency.value]
  return rate ? formatFiat(rate, currency.value) : null
})

// Which parts of the app this person uses. Off leaves their shops where they
// are, and only takes the link out of the navigation.
const { shopsEnabled, setShopsEnabled } = useShopPreference()
const shopsChoice = computed({
  get: () => shopsEnabled.value,
  set: (next: boolean) => setShopsEnabled(next)
})
// Two radios rather than a switch: the answer is a choice, and each one can say
// what it means.
const shopChoices = computed(() => [
  { label: t('settings.shopChoices.on'), value: true },
  { label: t('settings.shopChoices.off'), value: false }
])

// A payment settling — or failing — makes a short sound, because the person
// paying is holding the phone and looking at the shop, not at the screen.
const { enabled: soundsEnabled, setEnabled: setSoundsEnabled } = useTransactionSounds()
const soundsChoice = computed({
  get: () => soundsEnabled.value,
  set: (next: boolean) => setSoundsEnabled(next)
})

// A reminder that the monthly allowance reset unrefilled. Both actions need a
// gesture — the browser will not ask for permission otherwise — so the switch
// is the trigger, not a page load.
const notifications = usePushNotifications()
// Chromium hands over its install offer; the card below is where it is taken.
const install = useInstallPrompt()

// An iPhone cannot be told to install: Safari has no call for it, and a wallet's
// own browser cannot make a Home Screen icon at all. So iOS gets the two taps
// written out, and the card goes away once the icon is what opened the page.
// Read after mount, so the server and the first render agree on `false`.
const iosTab = ref(false)
onMounted(() => {
  iosTab.value = isIosTab(navigator.userAgent, navigator.maxTouchPoints, install.installed.value)
})

// The address to carry to Safari, for a page that is stuck in another app's
// browser. A wallet's browser often refuses the clipboard API, so the older
// call, made in the same tap, is the second try.
const copiedLink = ref(false)
let copiedReset: ReturnType<typeof setTimeout> | undefined
function copyWithSelection(text: string): boolean {
  const area = document.createElement('textarea')
  area.value = text
  area.setAttribute('readonly', '')
  area.style.position = 'fixed'
  area.style.opacity = '0'
  document.body.append(area)
  area.select()
  let done = false
  try {
    done = document.execCommand('copy')
  } catch {
    done = false
  }
  area.remove()
  return done
}
async function copyAppLink() {
  const link = window.location.origin
  let done = false
  try {
    await navigator.clipboard.writeText(link)
    done = true
  } catch {
    done = copyWithSelection(link)
  }
  if (!done) return
  copiedLink.value = true
  clearTimeout(copiedReset)
  copiedReset = setTimeout(() => {
    copiedLink.value = false
  }, 2_000)
}
onBeforeUnmount(() => clearTimeout(copiedReset))
const notificationsChoice = computed({
  get: () => notifications.subscribed.value,
  set: (next: boolean) => {
    void (next ? notifications.enable() : notifications.disable())
  }
})
</script>

<template>
  <UPageSection
    :title="$t('settings.title')"
    :description="$t('settings.description')"
  >
    <div class="mx-auto flex w-full max-w-3xl min-w-0 flex-col gap-6">
      <!-- About the app itself, not about any one setting: Chromium offers
           installing it, and nothing below needs the app to be installed. -->
      <UCard
        v-if="install.canInstall.value"
        class="min-w-0"
      >
        <div class="flex flex-wrap items-center justify-between gap-3">
          <div class="min-w-0">
            <h2 class="text-base font-semibold">
              {{ $t('settings.installAppTitle') }}
            </h2>
            <p class="text-sm text-muted">
              {{ $t('settings.installAppDescription') }}
            </p>
          </div>
          <UButton
            :label="$t('settings.installAppAction')"
            icon="i-lucide-download"
            color="neutral"
            variant="soft"
            size="sm"
            class="shrink-0"
            @click="install.install"
          />
        </div>
      </UCard>

      <UCard
        v-if="iosTab"
        class="min-w-0"
      >
        <div class="flex flex-col gap-3">
          <div class="min-w-0">
            <h2 class="text-base font-semibold">
              {{ $t('settings.installIosTitle') }}
            </h2>
            <p class="text-sm text-muted">
              {{ $t('settings.installIosDescription') }}
            </p>
          </div>
          <ol class="list-decimal space-y-1 ps-5 text-sm text-muted">
            <li>{{ $t('settings.installIosStepSafari') }}</li>
            <li>{{ $t('settings.installIosStepShare') }}</li>
            <li>{{ $t('settings.installIosStepAdd') }}</li>
          </ol>
          <div class="border-default flex justify-end border-t pt-4">
            <UButton
              :label="copiedLink ? $t('common.copied') : $t('settings.installIosCopy')"
              :icon="copiedLink ? 'i-lucide-check' : 'i-lucide-link'"
              color="neutral"
              variant="soft"
              size="sm"
              @click="copyAppLink"
            />
          </div>
        </div>
      </UCard>

      <UCard class="min-w-0">
        <template #header>
          <div>
            <h2 class="text-base font-semibold">
              {{ $t('settings.languageTitle') }}
            </h2>
            <p class="text-sm text-muted">
              {{ $t('settings.languageDescription') }}
            </p>
          </div>
        </template>

        <UFormField :label="$t('settings.languageLabel')">
          <USelect
            v-model="languageChoice"
            :items="languageItems"
            class="w-full sm:w-56"
          />
        </UFormField>
      </UCard>

      <UCard class="min-w-0">
        <template #header>
          <div>
            <h2 class="text-base font-semibold">
              {{ $t('settings.currencyTitle') }}
            </h2>
            <p class="text-sm text-muted">
              {{ $t('settings.currencyDescription') }}
            </p>
          </div>
        </template>

        <div class="flex flex-col gap-2">
          <UFormField :label="$t('settings.currencyLabel')">
            <USelect
              v-model="currencyChoice"
              :items="currencyItems"
              class="w-full sm:w-56"
            />
          </UFormField>
          <!-- Its own line: beside the select it hung halfway down the field. -->
          <p
            v-if="rateHint"
            class="text-xs text-muted tabular-nums"
          >
            {{ $t('settings.rateHint', { rate: rateHint }) }}
          </p>
        </div>
      </UCard>

      <UCard class="min-w-0">
        <template #header>
          <div>
            <h2 class="text-base font-semibold">
              {{ $t('settings.shopsTitle') }}
            </h2>
            <p class="text-sm text-muted">
              {{ $t('settings.shopsDescription') }}
            </p>
          </div>
        </template>

        <div class="flex flex-col gap-4">
          <div>
            <p class="text-sm font-medium">
              {{ $t('settings.useShops') }}
            </p>
            <p class="text-sm text-muted">
              {{ $t('settings.shopsOffHint') }}
            </p>
          </div>

          <!-- The paragraph above names the group, so the legend would repeat
               it; `aria-label` gives the radiogroup the same name. -->
          <URadioGroup
            v-model="shopsChoice"
            :items="shopChoices"
            :aria-label="$t('settings.useShops')"
          />

          <div
            v-if="shopsEnabled"
            class="border-default flex justify-end border-t pt-4"
          >
            <UButton
              to="/shops"
              :label="$t('settings.openShops')"
              icon="i-lucide-store"
              trailing-icon="i-lucide-arrow-right"
              color="neutral"
              variant="soft"
              size="sm"
            />
          </div>
        </div>
      </UCard>

      <UCard class="min-w-0">
        <template #header>
          <div>
            <h2 class="text-base font-semibold">
              {{ $t('settings.soundsTitle') }}
            </h2>
            <p class="text-sm text-muted">
              {{ $t('settings.soundsDescription') }}
            </p>
          </div>
        </template>

        <div class="flex flex-col gap-2">
          <UFormField :label="$t('settings.soundsLabel')">
            <USwitch
              v-model="soundsChoice"
              :label="$t('settings.soundsSwitch')"
            />
          </UFormField>
        </div>
      </UCard>

      <UCard class="min-w-0">
        <template #header>
          <div>
            <h2 class="text-base font-semibold">
              {{ $t('settings.notificationsTitle') }}
            </h2>
            <p class="text-sm text-muted">
              {{ $t('settings.notificationsDescription') }}
            </p>
          </div>
        </template>

        <div class="flex flex-col gap-3">
          <UFormField :label="$t('settings.notificationsLabel')">
            <USwitch
              v-model="notificationsChoice"
              :label="$t('settings.notificationsSwitch')"
              :disabled="!notifications.available.value || notifications.busy.value"
            />
          </UFormField>

          <p
            v-if="!notifications.supported.value && !notifications.needsInstall.value"
            class="text-sm text-muted"
          >
            {{ $t('settings.notificationsUnsupported') }}
          </p>

          <!-- The steps are in the card above, written once. This only says
               what the switch is waiting for. -->
          <p
            v-if="notifications.needsInstall.value"
            class="text-sm text-muted"
          >
            {{ $t('settings.notificationsNeedsInstall') }}
          </p>

          <UAlert
            v-if="notifications.failure.value"
            color="error"
            variant="subtle"
            icon="i-lucide-circle-alert"
            :description="notifications.failure.value"
          />

          <div
            v-if="notifications.subscribed.value"
            class="border-default flex justify-end border-t pt-4"
          >
            <UButton
              :label="$t('settings.notificationsTest')"
              icon="i-lucide-bell-ring"
              color="neutral"
              variant="soft"
              size="sm"
              :loading="notifications.busy.value"
              @click="notifications.sendTest"
            />
          </div>
        </div>
      </UCard>

      <p class="text-xs text-muted">
        {{ $t('settings.browserNote') }}
      </p>
    </div>
  </UPageSection>
</template>
