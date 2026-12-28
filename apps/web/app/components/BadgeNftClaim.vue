<script setup lang="ts">
import { computed } from 'vue'
import { useBadgeNfts } from '~/composables/useBadgeNfts'
import { explorerAddressUrl } from '~/utils/explorer'

/**
 * Claims the NFT of one earned badge. It says beside the button that the NFT
 * cannot be sold, and that claiming makes a private badge public. Shows nothing
 * where the server hands none out.
 */
const props = defineProps<{ badge: string }>()
const emit = defineEmits<{ leave: [] }>()

const { status, claiming, failure, claim } = useBadgeNfts()

const mint = computed(() => status.value?.claimed.find(nft => nft.badge === props.badge)?.mint ?? '')
const explorer = computed(() => status.value ? explorerAddressUrl(mint.value, status.value.cluster) : null)
const shown = computed(() => Boolean(status.value?.available || mint.value))
</script>

<template>
  <section
    v-if="status && shown"
    class="flex w-full flex-col gap-3 rounded-xl border border-default p-4 text-start"
  >
    <div class="flex flex-wrap items-center justify-between gap-2">
      <h3 class="text-sm font-semibold">
        {{ $t('profile.progress.nft.title') }}
      </h3>
      <UBadge
        v-if="mint"
        :label="$t('profile.progress.nft.claimed')"
        icon="i-lucide-check"
        color="success"
        variant="subtle"
        size="sm"
      />
    </div>

    <p class="text-sm text-muted">
      {{ $t('profile.progress.nft.notForSale') }}
    </p>
    <p
      v-if="!mint"
      class="text-sm text-muted"
    >
      {{ $t('profile.progress.nft.public') }}
    </p>
    <p
      v-else-if="status.cluster === 'devnet'"
      class="text-sm text-muted"
    >
      {{ $t('profile.progress.nft.testNetwork') }}
    </p>

    <p
      v-if="failure"
      class="text-sm text-error"
      role="alert"
    >
      {{ failure }}
    </p>

    <UButton
      v-if="mint && explorer"
      :label="$t('profile.progress.nft.view')"
      :to="explorer"
      target="_blank"
      icon="i-lucide-external-link"
      color="neutral"
      variant="subtle"
      class="self-start"
    />
    <UButton
      v-else-if="!mint && !status.wallet_linked"
      :label="$t('profile.progress.actions.linkWallet')"
      to="/profile"
      icon="i-lucide-wallet"
      class="self-start"
      @click="emit('leave')"
    />
    <UButton
      v-else-if="!mint"
      :label="$t('profile.progress.nft.claim')"
      icon="i-lucide-gem"
      :loading="claiming"
      class="self-start"
      @click="claim(badge)"
    />
  </section>
</template>
