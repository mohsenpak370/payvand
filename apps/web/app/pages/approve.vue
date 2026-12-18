<script setup lang="ts">
/**
 * Plan 0030: approves the installed iPhone app's allowance, inside the wallet's
 * own browser.
 *
 * The installed app keeps its session key and can never receive a wallet's
 * answer. It issues a ticket naming its key's public half; this page reads it
 * with no session, signs the usual allowance transaction for that key with the
 * account's linked wallet, and closes the ticket. The app sees the key on chain
 * when the person goes back to it.
 *
 * Only the linked wallet named by the ticket may sign: a ticket cannot make a
 * stranger's wallet fund someone else's key.
 */
import { address, type Address } from '@vue-solana/nuxt/kit'
import { allowanceKeyLabel, type AllowanceTicket } from '~/composables/useAllowanceTicket'
import { shorten } from '~/utils/profileFormat'

const { t } = useI18n()
const route = useRoute()

useSeoMeta({ title: t('approve.metaTitle') })

const { read, close } = useAllowanceTicket()
const { publicKey } = useSolanaWallet()

const ticket = computed(() => String(route.query.ticket ?? '').trim())
const request = ref<AllowanceTicket | null>(null)
const loadFailure = ref('')
const approved = ref(false)
const sessionKey = ref<Address | null>(null)

const {
  connected,
  activeCurrency,
  limitAmount,
  busy,
  failure,
  failureTitle,
  success,
  view,
  budgetsRead,
  saveLimit,
  rotateToThisDevice,
  refill
} = useBudgetPage({ sessionKey })

onMounted(async () => {
  if (!ticket.value) return
  try {
    const loaded = await read(ticket.value)
    request.value = loaded
    activeCurrency.value = loaded.currency
    // After the currency switch has run its own default-limit swap.
    await nextTick()
    limitAmount.value = String(loaded.limit)
    sessionKey.value = address(loaded.session_key)
  } catch (error) {
    loadFailure.value = apiErrorMessage(error, t('approve.gone'))
  }
})

const wrongWallet = computed(() =>
  Boolean(connected.value && publicKey.value && request.value
    && publicKey.value !== request.value.wallet)
)

/** Refill and "move here" work from what the chain holds, so they need it read. */
const canApprove = computed(() => {
  const current = request.value
  if (!current || !connected.value || wrongWallet.value || !budgetsRead.value) return false
  return current.intent === 'save' || Boolean(view.value)
})

const summary = computed(() => {
  const current = request.value
  if (!current) return ''
  if (current.intent === 'refill') return t('approve.refill')
  if (current.intent === 'rotate') return t('approve.rotate')
  return t('approve.save', {
    limit: budgetAmountLabel(current.currency, budgetBaseUnits(current.currency, current.limit))
  })
})

async function approve() {
  const current = request.value
  if (!current || !canApprove.value) return
  if (current.intent === 'refill') await refill()
  else if (current.intent === 'rotate') await rotateToThisDevice()
  else await saveLimit()
  if (success.value && !failure.value) {
    approved.value = true
    // The allowance is on chain either way; closing only stops a second showing.
    await close(ticket.value).catch(() => {})
  }
}
</script>

<template>
  <UPageSection
    :title="$t('approve.title')"
    :description="$t('approve.description')"
  >
    <div class="mx-auto flex w-full max-w-lg min-w-0 flex-col gap-4">
      <UAlert
        v-if="!ticket"
        color="warning"
        variant="subtle"
        icon="i-lucide-link-2-off"
        :title="$t('approve.noTicketTitle')"
        :description="$t('approve.noTicket')"
      />

      <UAlert
        v-else-if="loadFailure"
        color="warning"
        variant="subtle"
        icon="i-lucide-clock"
        :title="$t('approve.goneTitle')"
        :description="loadFailure"
      />

      <UAlert
        v-else-if="approved"
        color="success"
        variant="subtle"
        icon="i-lucide-check"
        :title="$t('approve.doneTitle')"
        :description="$t('approve.doneBody')"
      />

      <template v-else-if="request">
        <UCard>
          <div class="flex flex-col gap-4">
            <p class="text-sm">
              {{ summary }}
            </p>
            <p class="text-sm text-muted">
              {{ $t('approve.moves') }}
            </p>
            <!-- A ticket can be made by anyone holding this account's login, so
                 the person matches the key with the one their own app shows. -->
            <p class="text-sm font-medium">
              {{ $t('approve.key', { key: allowanceKeyLabel(request.session_key) }) }}
            </p>

            <!-- This page signs for the app's key itself, so WalletConnect only
                 connects here and starts no link. -->
            <WalletConnect hide-link />

            <UAlert
              v-if="wrongWallet"
              color="error"
              variant="subtle"
              icon="i-lucide-wallet"
              :title="$t('approve.wrongWalletTitle')"
              :description="$t('approve.wrongWallet', { wallet: shorten(request.wallet) })"
              class="text-start"
            />

            <UAlert
              v-if="failure"
              color="error"
              variant="subtle"
              icon="i-lucide-circle-alert"
              :title="failureTitle || $t('approve.failureTitle')"
              :description="failure"
              class="text-start"
            />

            <UButton
              v-if="connected && !wrongWallet"
              :label="$t('approve.approve')"
              icon="i-lucide-check"
              block
              :loading="busy || !budgetsRead"
              :disabled="!canApprove"
              @click="approve"
            />
          </div>
        </UCard>
      </template>
    </div>
  </UPageSection>
</template>
