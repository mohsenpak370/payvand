<script setup lang="ts">
/**
 * The wallet card: what is linked, what is connected, and the one-signature
 * action that joins them. The linking workflow lives in useProfileWallet; this
 * card only shows its state and passes the button presses up.
 */
defineProps<{
  linkedWallet: string | null
  showWelcome: boolean
  switchNeeded: boolean
  /** The wallet that is connected, as the page names it. */
  walletName: string
  /** Whether this wallet can be reopened in its own browser to finish the link. */
  canOpenInWallet: boolean
  openingInWallet: boolean
  connected: boolean
  publicKey: string | null
  /** Whether the connected wallet can sign in, the only proof that links it. */
  canSignIn: boolean
  connecting: boolean
  signing: boolean
  linking: boolean
  linkFailure: string
  unlinkFailure: string
  /** The shared disconnect action stopped because an allowance is open. */
  unlinkBlocked: boolean
  unlinking: boolean
  /** Connects a picked wallet and links it in one wallet visit, when it can. */
  connectWith?: (wallet: Parameters<typeof walletSignsInOnConnect>[0]) => Promise<boolean>
  /** In the installed iPhone app, links a picked wallet from its own browser. */
  handOff?: (wallet: { name?: string }) => Promise<void>
}>()

const emit = defineEmits<{
  link: []
  disconnect: []
  walletPicked: []
  openInWallet: []
}>()
</script>

<template>
  <UCard class="min-w-0">
    <template #header>
      <div class="flex flex-col gap-1">
        <div class="flex items-center gap-2">
          <h2 class="text-base font-semibold whitespace-nowrap">
            {{ $t('profile.walletTitle') }}
          </h2>
          <UBadge
            v-if="linkedWallet"
            color="success"
            variant="subtle"
            size="sm"
          >
            {{ $t('profile.linked') }}
          </UBadge>
        </div>
        <p class="text-sm text-muted">
          {{ $t('profile.walletDescription') }}
        </p>
      </div>
    </template>

    <div class="flex flex-col gap-4">
      <UAlert
        v-if="showWelcome"
        color="info"
        variant="subtle"
        icon="i-lucide-party-popper"
        :title="$t('profile.welcomeTitle')"
        :description="$t('profile.welcomeDescription')"
      />

      <!-- A linked wallet has one action here: disconnect, which also removes it
           from the account. The plain disconnect in WalletConnect would hide
           that second step, so it is off and the button below does both. -->
      <!-- A linked wallet signs in and pays without a live connection here, so
           the connect choices are only for a card with nothing linked yet. -->
      <WalletConnect
        v-if="!linkedWallet || connected"
        :hide-disconnect="!!linkedWallet"
        hide-link
        :connect-with="connectWith"
        :hand-off="handOff"
        @picked="emit('walletPicked')"
      />

      <UAlert
        v-if="linkedWallet"
        color="success"
        variant="subtle"
        icon="i-lucide-wallet-cards"
        :title="$t('profile.linkedTitle')"
      >
        <!--
          The address has no spaces to break at, so it is allowed to break
          mid-token; otherwise it pushes the whole card wider than a phone.
        -->
        <template #description>
          {{ $t('profile.linkedSignsIn') }}
          <span class="break-all">{{ linkedWallet }}</span>
        </template>
      </UAlert>

      <UAlert
        v-else-if="connected && publicKey"
        color="info"
        variant="subtle"
        icon="i-lucide-link"
        :title="$t('profile.connectTitle')"
        :description="$t('profile.connectDescription')"
      />

      <p
        v-if="linkedWallet"
        class="-mt-2 text-xs text-muted"
      >
        {{ $t('profile.receiveNote') }}
      </p>

      <UAlert
        v-if="linkedWallet && switchNeeded && publicKey"
        color="warning"
        variant="subtle"
        icon="i-lucide-repeat"
        :title="$t('profile.differentWalletTitle')"
        :description="$t('profile.differentWalletDescription', {
          linked: shorten(linkedWallet),
          connected: shorten(publicKey)
        })"
      />

      <UAlert
        v-if="linkFailure"
        color="error"
        variant="subtle"
        icon="i-lucide-circle-alert"
        :title="$t('profile.linkFailureTitle')"
        :description="linkFailure"
      />

      <UAlert
        v-if="unlinkFailure && !unlinkBlocked"
        color="error"
        variant="subtle"
        icon="i-lucide-circle-alert"
        :title="$t('profile.unlinkFailureTitle')"
        :description="unlinkFailure"
      />

      <UButton
        v-if="connected && publicKey && !linkedWallet && canSignIn"
        :label="$t('profile.linkThisWallet')"
        icon="i-lucide-link"
        :loading="linking || signing || connecting"
        @click="emit('link')"
      />

      <!--
        A wallet that connected from a browser on the phone can hold an address
        but not sign in to link it. The one way through is the same
        page inside the wallet's own browser, so say that instead of offering a
        button that cannot work.
      -->
      <template v-if="connected && publicKey && !linkedWallet && !canSignIn">
        <UAlert
          color="warning"
          variant="subtle"
          icon="i-lucide-key-round"
          :title="$t('profile.deepLinkTitle')"
          :description="$t('profile.deepLinkBody', { wallet: walletName || $t('profile.yourWallet') })"
          class="text-start"
        />
        <!--
          The button asks for a one-time ticket first, so the page that opens in
          the wallet can finish the link without this browser's session.
        -->
        <UButton
          v-if="canOpenInWallet"
          :label="$t('profile.openInWallet', { wallet: walletName || $t('profile.yourWallet') })"
          icon="i-lucide-external-link"
          :loading="openingInWallet"
          block
          @click="emit('openInWallet')"
        />
      </template>

      <UButton
        v-if="switchNeeded && publicKey && canSignIn"
        :label="$t('profile.switchWallet')"
        icon="i-lucide-repeat"
        :loading="linking || signing"
        @click="emit('link')"
      />

      <div
        v-if="linkedWallet"
        class="flex flex-wrap items-center justify-between gap-3 border-t border-default pt-3"
      >
        <p class="text-xs text-muted">
          {{ $t('profile.unlinkHint') }}
        </p>
        <UButton
          :label="$t('wallet.disconnect')"
          icon="i-lucide-unplug"
          color="neutral"
          variant="soft"
          size="sm"
          :loading="unlinking"
          @click="emit('disconnect')"
        />
      </div>

      <UAlert
        v-if="unlinkBlocked"
        color="warning"
        variant="subtle"
        icon="i-lucide-lock"
        :title="$t('profile.unlinkBlockedTitle')"
      >
        <template #description>
          {{ $t('profile.unlinkBlocked') }}
          <NuxtLink
            to="/budget"
            class="font-medium text-primary underline-offset-4 hover:underline"
          >
            {{ $t('profile.unlinkBlockedAction') }}
          </NuxtLink>
        </template>
      </UAlert>
    </div>
  </UCard>
</template>
