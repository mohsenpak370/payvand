<script setup lang="ts">
import { kidsPracticePath } from '#shared/kids'
import { pickKidsValidators, type KidsValidator } from '~/utils/kidsValidators'

/** A walkthrough with real validators. It sends nothing: a kids wallet has no SOL. */
const { locale } = useI18n()
const { client } = useSolanaClient()
const { completeLab } = useKidsMode()

const validators = ref<KidsValidator[]>([])
const failed = ref(false)
const picked = ref<KidsValidator | null>(null)
const finished = ref(false)

const STEPS = ['warmup', 'rewards', 'back'] as const
const number = computed(() => new Intl.NumberFormat(locale.value, { maximumFractionDigits: 0 }))
const short = (address: string) => `${address.slice(0, 4)}…${address.slice(-4)}`

async function load() {
  failed.value = false
  try {
    const accounts = await client.rpc.getVoteAccounts({ commitment: 'confirmed' }).send()
    validators.value = pickKidsValidators(accounts.current)
    failed.value = !validators.value.length
  } catch {
    failed.value = true
  }
}

function finish() {
  finished.value = true
  completeLab('pick-validator')
}

onMounted(load)
</script>

<template>
  <div class="flex flex-col gap-6">
    <div>
      <h1 class="text-3xl font-bold">
        {{ $t('kids.stake.title') }}
      </h1>
      <p class="text-muted mt-2 text-lg">
        {{ $t('kids.stake.intro') }}
      </p>
    </div>
    <UAlert
      color="info"
      variant="subtle"
      icon="i-lucide-info"
      :title="$t('kids.stake.noCoins')"
    />

    <KidsLoadError
      v-if="failed"
      @retry="load"
    />
    <USkeleton
      v-else-if="!validators.length"
      class="h-64 w-full"
    />
    <fieldset v-else>
      <legend class="text-xl font-bold">
        {{ $t('kids.stake.pick') }}
      </legend>
      <div class="mt-3 flex flex-col gap-3">
        <button
          v-for="validator in validators"
          :key="validator.address"
          type="button"
          :aria-pressed="picked?.address === validator.address"
          class="focus-visible:outline-3 outline-primary/25 flex min-h-16 flex-wrap items-center justify-between gap-2 rounded-xl border-2 p-4 text-start"
          :class="picked?.address === validator.address ? 'border-primary bg-primary/10' : 'border-default hover:bg-elevated'"
          @click="picked = validator"
        >
          <span
            dir="ltr"
            class="font-mono font-semibold"
          >🖥️ {{ short(validator.address) }}</span>
          <span class="text-sm">
            <span class="block">{{ $t('kids.stake.staked', { amount: number.format(validator.stake) }) }}</span>
            <span class="block font-semibold">{{ $t('kids.stake.commission', { percent: number.format(validator.commission) }) }}</span>
          </span>
        </button>
      </div>
    </fieldset>

    <section
      v-if="picked"
      class="flex flex-col gap-4"
    >
      <p class="text-lg">
        {{ $t('kids.stake.keeps', {
          validator: number.format(picked.commission),
          you: number.format(100 - picked.commission)
        }) }}
      </p>
      <h2 class="text-xl font-bold">
        {{ $t('kids.stake.next') }}
      </h2>
      <ol class="list-decimal space-y-2 ps-5 text-lg">
        <li
          v-for="step in STEPS"
          :key="step"
        >
          {{ $t(`kids.stake.steps.${step}`) }}
        </li>
      </ol>
      <UButton
        v-if="!finished"
        size="xl"
        block
        icon="i-lucide-check"
        :label="$t('kids.stake.finish')"
        @click="finish"
      />
      <UButton
        v-else
        :to="kidsPracticePath()"
        size="xl"
        block
        icon="i-lucide-wallet"
        :label="$t('kids.stake.backToPractice')"
      />
    </section>
  </div>
</template>
