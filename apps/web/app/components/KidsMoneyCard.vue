<script setup lang="ts">
import { computed, onMounted } from 'vue'
import type { KidsCurrency } from '#shared/kids'
import { useKidsAirdrop } from '~/composables/useKidsAirdrop'
import { useKidsMode } from '~/composables/useKidsMode'
import KidsCopyButton from './KidsCopyButton.vue'

/**
 * Where a child's test money comes from: our one airdrop, then Circle's own
 * faucet, which they can use again and again. The faucet is the one link in kids
 * mode that leaves the app, so it opens beside it and says whose page it is.
 */
const props = defineProps<{
  /** The browser wallet's address. */
  wallet: string
  currency: KidsCurrency
}>()

const emit = defineEmits<{ received: [], faucet: [] }>()

const airdrop = useKidsAirdrop()
const { completeLab } = useKidsMode()
onMounted(airdrop.load)

const coin = computed(() => props.currency.toUpperCase())
const STEPS = ['copy', 'open', 'choose', 'paste', 'back'] as const

async function claim() {
  if (!await airdrop.claim(props.wallet, props.currency)) return
  completeLab('airdrop-claimed')
  emit('received')
}
</script>

<template>
  <UCard>
    <div class="flex flex-col gap-5">
      <div class="flex flex-col gap-3">
        <h2 class="text-lg font-semibold">
          {{ $t('kids.airdrop.title') }}
        </h2>
        <p
          v-if="airdrop.received.value"
          class="text-muted"
        >
          {{ $t('kids.airdrop.received') }}
        </p>
        <UButton
          v-else
          size="xl"
          block
          icon="i-lucide-gift"
          :label="$t('kids.airdrop.claim', { coin })"
          :loading="airdrop.claiming.value"
          @click="claim"
        />
        <div aria-live="polite">
          <UAlert
            v-if="airdrop.failure.value"
            color="warning"
            variant="subtle"
            icon="i-lucide-hourglass"
            :title="airdrop.failure.value"
          />
        </div>
      </div>

      <section class="border-default flex flex-col gap-3 border-t pt-5">
        <h3 class="font-semibold">
          {{ $t('kids.faucet.title', { coin }) }}
        </h3>
        <p class="text-muted text-sm">
          {{ $t('kids.faucet.intro') }}
        </p>
        <ol class="list-decimal space-y-2 ps-5">
          <li
            v-for="step in STEPS"
            :key="step"
          >
            {{ $t(`kids.faucet.steps.${step}`, { coin }) }}
          </li>
        </ol>
        <p
          dir="ltr"
          class="bg-elevated select-all break-all rounded-md p-3 font-mono text-sm"
        >
          {{ wallet }}
        </p>
        <div class="flex flex-col gap-2 sm:flex-row">
          <KidsCopyButton
            :value="wallet"
            :label="$t('kids.faucet.copy')"
          />
          <UButton
            size="xl"
            block
            color="neutral"
            variant="outline"
            to="https://faucet.circle.com/"
            target="_blank"
            rel="noopener noreferrer"
            trailing-icon="i-lucide-external-link"
            :label="$t('kids.faucet.open')"
            @click="emit('faucet')"
          />
        </div>
        <UAlert
          color="info"
          variant="subtle"
          icon="i-lucide-shield-check"
          :title="$t('kids.faucet.safety')"
        />
      </section>
    </div>
  </UCard>
</template>
