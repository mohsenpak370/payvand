<script setup lang="ts">
import { computed, ref } from 'vue'
import { KIDS_CURRENCIES, type KidsCurrency } from '#shared/kids'
import { KIDS_NICKNAME_MAX, type KidsProfile } from '~/utils/kidsProfile'

/** The first screen: a nickname and the one coin this child will use. */
const emit = defineEmits<{ start: [profile: KidsProfile] }>()

const nickname = ref('')
const currency = ref<KidsCurrency | null>(null)
const ready = computed(() => nickname.value.trim().length > 0 && currency.value !== null)

function submit() {
  if (!ready.value) return
  emit('start', {
    nickname: nickname.value.trim().slice(0, KIDS_NICKNAME_MAX),
    currency: currency.value!
  })
}
</script>

<template>
  <form
    class="flex flex-col gap-6"
    @submit.prevent="submit"
  >
    <div>
      <h1 class="text-3xl font-bold">
        {{ $t('kids.setup.title') }}
      </h1>
      <p class="text-muted mt-2 text-lg">
        {{ $t('kids.setup.intro') }}
      </p>
    </div>

    <UFormField
      :label="$t('kids.setup.nickname')"
      :help="$t('kids.setup.nicknameHelp')"
      size="xl"
    >
      <UInput
        v-model="nickname"
        :maxlength="KIDS_NICKNAME_MAX"
        name="kids-nickname"
        autocomplete="off"
        size="xl"
        class="w-full"
      />
    </UFormField>

    <fieldset>
      <legend class="font-medium">
        {{ $t('kids.setup.coin') }}
      </legend>
      <p class="text-muted mt-1 text-sm">
        {{ $t('kids.setup.coinHelp') }}
      </p>
      <div class="mt-3 grid grid-cols-2 gap-3">
        <button
          v-for="coin in KIDS_CURRENCIES"
          :key="coin"
          type="button"
          :aria-pressed="currency === coin"
          class="focus-visible:outline-3 outline-primary/25 flex min-h-28 flex-col items-center justify-center gap-1 rounded-xl border-2 p-3 text-center"
          :class="currency === coin ? 'border-primary bg-primary/10' : 'border-default hover:bg-elevated'"
          @click="currency = coin"
        >
          <span
            aria-hidden="true"
            class="text-3xl font-bold"
          >{{ coin === 'usdc' ? '$' : '€' }}</span>
          <span class="text-lg font-bold">{{ coin.toUpperCase() }}</span>
          <span class="text-muted text-sm">{{ $t(`kids.setup.${coin}`) }}</span>
        </button>
      </div>
    </fieldset>

    <UButton
      type="submit"
      size="xl"
      block
      icon="i-lucide-rocket"
      :disabled="!ready"
      :label="$t('kids.setup.start')"
    />
  </form>
</template>
