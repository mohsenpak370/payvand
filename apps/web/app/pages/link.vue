<script setup lang="ts">
/**
 * Finishes a wallet link inside the wallet's own browser.
 *
 * That browser opens with no session of this app, so it cannot link as the
 * account. The profile hands it a one-time ticket instead: this page proves the
 * wallet with the usual challenge signature, and the ticket says which account
 * to attach it to. The person then goes back to the browser where they started
 * and reloads the profile.
 */
import { useWaitForVisible } from '~/composables/useWaitForVisible'

const { t } = useI18n()
const route = useRoute()

useSeoMeta({ title: t('link.metaTitle') })

const { walletChallenge, linkWalletWithTicket } = useAuth()
const { publicKey, connected, canSignMessage } = useSolanaWallet()
const { execute: signMessage } = useSolanaSignMessage()
const waitForPageVisible = useWaitForVisible()

const ticket = computed(() => String(route.query.ticket ?? '').trim())
const linked = ref(false)
const working = ref(false)
const failure = ref('')

/** The wallet that was picked here links itself once it can sign. */
async function finish() {
  const address = publicKey.value
  if (!address || !connected.value || !canSignMessage.value) return
  if (!ticket.value || linked.value || working.value) return

  working.value = true
  failure.value = ''
  try {
    if (!(await waitForPageVisible())) return
    const issued = await walletChallenge(address, 'link')
    const result = await signMessage(new TextEncoder().encode(issued.message))
    await linkWalletWithTicket(ticket.value, address, base58Encode(result.signature))
    linked.value = true
  } catch (error) {
    failure.value = apiErrorMessage(error, t('link.failure'))
  } finally {
    working.value = false
  }
}

watch([connected, publicKey, canSignMessage], () => void finish(), {
  immediate: true
})
</script>

<template>
  <UPageSection
    :title="$t('link.title')"
    :description="$t('link.description')"
  >
    <div class="mx-auto flex w-full max-w-lg min-w-0 flex-col gap-4">
      <UAlert
        v-if="!ticket"
        color="warning"
        variant="subtle"
        icon="i-lucide-link-2-off"
        :title="$t('link.noTicketTitle')"
        :description="$t('link.noTicket')"
      />

      <UAlert
        v-else-if="linked"
        color="success"
        variant="subtle"
        icon="i-lucide-check"
        :title="$t('link.doneTitle')"
        :description="$t('link.doneBody')"
      />

      <template v-else>
        <UAlert
          v-if="failure"
          color="error"
          variant="subtle"
          icon="i-lucide-circle-alert"
          :title="$t('link.failureTitle')"
          :description="failure"
        />

        <UCard>
          <WalletConnect />
        </UCard>
      </template>
    </div>
  </UPageSection>
</template>
