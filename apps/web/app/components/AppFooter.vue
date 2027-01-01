<script setup lang="ts">
const { t } = useI18n()
const { version } = useRuntimeConfig().public

/** From the first year in LICENSE to the year on this device. */
const copyrightYear = computed(() => {
  const now = new Date().getFullYear()
  return now > 2026 ? `2026–${now}` : '2026'
})

const columns = computed(() => [
  {
    label: t('footer.groups.product'),
    children: [
      { label: t('footer.links.createPayment'), to: '/payment' },
      { label: t('footer.links.scanAndPay'), to: '/scan' },
      { label: t('footer.links.learn'), to: '/learn' },
      { label: t('footer.links.blog'), to: '/blog' }
    ]
  },
  {
    label: t('footer.groups.company'),
    children: [
      { label: t('footer.links.about'), to: '/about' },
      { label: t('footer.links.contact'), to: '/contact' }
    ]
  },
  {
    label: t('footer.groups.legal'),
    children: [
      { label: t('footer.links.terms'), to: '/terms' },
      { label: t('footer.links.privacy'), to: '/privacy' }
    ]
  }
])
</script>

<template>
  <UFooter>
    <template #top>
      <UContainer>
        <UFooterColumns :columns="columns">
          <template #left>
            <div class="max-w-sm">
              <NuxtLink
                to="/"
                :aria-label="$t('app.brandHome')"
                class="focus-visible:outline-3 outline-primary/25 inline-flex items-center gap-2 rounded-md"
              >
                <img
                  src="/logo.png"
                  alt=""
                  width="356"
                  height="368"
                  class="h-8 w-auto shrink-0"
                >
                <span class="relative text-xl font-bold">
                  <span class="text-primary">{{ $t('app.brandWord.lead') }}</span>{{ $t('app.brandWord.rest') }}
                </span>
              </NuxtLink>

              <p class="text-muted mt-4 pr-4 text-sm leading-relaxed">
                {{ $t('footer.tagline') }}
              </p>
            </div>
          </template>
        </UFooterColumns>
      </UContainer>
    </template>

    <template #left>
      <p class="text-muted text-sm">
        {{ $t('footer.copyright', { year: copyrightYear, version: `v${version}` }) }}
      </p>
    </template>

    <template #right>
      <div class="flex items-center gap-2">
        <UButton
          to="https://solana.com/docs"
          target="_blank"
          rel="noopener noreferrer"
          icon="i-lucide-book-open"
          :label="$t('footer.solanaDocs')"
          color="neutral"
          variant="ghost"
          size="sm"
        />
        <UButton
          to="https://github.com/mohsenpak370/payvand"
          target="_blank"
          rel="noopener noreferrer"
          icon="i-lucide-github"
          :label="$t('footer.github')"
          color="neutral"
          variant="ghost"
          size="sm"
        />
      </div>
    </template>
  </UFooter>
</template>
