<script setup lang="ts">
import { MAX_EMAIL_LENGTH } from '~/utils/inputLimits'

// The first thing a seller should learn is that the money is test money, and
// the second is how to hear when it is not. This card is both: a plain
// statement of what Payvand is today, and a waiting list for taking real
// payments with it later.
const { t } = useI18n()
const config = useRuntimeConfig()

const email = ref('')
const busy = ref(false)
const joined = ref(false)
const failure = ref('')

const canJoin = computed(() => !busy.value && email.value.trim().length > 0)

async function join() {
  if (!canJoin.value) return
  busy.value = true
  failure.value = ''
  try {
    await $fetch(`${config.public.apiBase}/api/waitlist`, {
      method: 'POST',
      body: { email: email.value.trim() }
    })
    // The API answers the same for an address already on the list, so the
    // seller is never told they are second.
    joined.value = true
    email.value = ''
  } catch (error) {
    failure.value = apiErrorMessage(
      error,
      t('waitlist.joinFailure')
    )
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <!-- This card is the one thing on the page that says the money is not
       real, and it should not read as another section: the beam rides its
       border until the seller has joined, on a surface one shade darker than
       the page in either theme (Nuxt UI's muted surface is lighter in dark
       mode, so the shades are named), with more room inside than the cards
       around it. Its outline is a border, not the card's usual outer ring,
       which the beam's clipping would cut off. -->
  <BorderBeam
    class="rounded-lg"
    :active="!joined"
  >
    <UCard
      class="border-default border bg-neutral-50 ring-0 dark:bg-neutral-800"
      :ui="{ body: 'p-6 sm:p-10' }"
    >
      <div class="flex items-center gap-3">
        <div
          class="bg-warning/10 flex size-10 shrink-0 items-center justify-center rounded-full"
        >
          <UIcon
            name="i-lucide-flask-conical"
            class="text-warning size-5"
          />
        </div>
        <h2 class="text-xl font-bold sm:text-2xl">
          {{ $t('waitlist.title') }}
        </h2>
      </div>

      <div class="mt-4">
        <p class="text-muted text-sm leading-relaxed">
          {{ $t('waitlist.body') }}
        </p>
        <p class="text-muted mt-2 text-sm leading-relaxed">
          {{ $t('waitlist.invite') }}
        </p>

        <UAlert
          v-if="failure"
          color="error"
          variant="subtle"
          icon="i-lucide-circle-alert"
          :title="$t('waitlist.alertTitle')"
          :description="failure"
          class="mt-4"
        />

        <form
          v-if="!joined"
          class="mt-6 flex flex-col gap-3 sm:flex-row"
          @submit.prevent="join"
        >
          <UInput
            v-model="email"
            :maxlength="MAX_EMAIL_LENGTH"
            type="email"
            name="email"
            autocomplete="email"
            :placeholder="$t('waitlist.placeholder')"
            size="xl"
            class="w-full"
            :disabled="busy"
          />
          <UButton
            type="submit"
            :loading="busy"
            :disabled="!canJoin"
            size="xl"
            class="justify-center sm:shrink-0"
            :label="$t('waitlist.join')"
          />
        </form>

        <UAlert
          v-else
          color="success"
          variant="subtle"
          icon="i-lucide-circle-check"
          :title="$t('waitlist.successTitle')"
          :description="$t('waitlist.successBody')"
          class="mt-4"
        />
      </div>
    </UCard>
  </BorderBeam>
</template>
