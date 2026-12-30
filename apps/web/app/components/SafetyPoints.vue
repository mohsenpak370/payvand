<script setup lang="ts">
/**
 * The four safety points shown on the home page and the About page. Each point
 * links to the guide that explains it in full.
 */
interface SafetyLink {
  labelKey: string
  to: string
}

interface SafetyPoint {
  key: string
  icon: string
  titleKey: string
  bodyKey: string
  links: SafetyLink[]
}

const points: SafetyPoint[] = [
  {
    key: 'scan',
    icon: 'i-lucide-shield-check',
    titleKey: 'safety.points.scan.title',
    bodyKey: 'safety.points.scan.body',
    links: [
      { labelKey: 'home.faq.links.checkingBeforeSign', to: '/learn/checking-before-you-sign' },
      { labelKey: 'home.faq.links.payvandVsWallet', to: '/learn/what-payvand-adds-to-a-wallet' }
    ]
  },
  {
    key: 'coin',
    icon: 'i-lucide-badge-check',
    titleKey: 'safety.points.coin.title',
    bodyKey: 'safety.points.coin.body',
    links: [
      { labelKey: 'home.faq.links.payvandVsWallet', to: '/learn/what-payvand-adds-to-a-wallet' },
      { labelKey: 'home.faq.links.stablecoins', to: '/learn/stablecoins-explained' }
    ]
  },
  {
    key: 'pay',
    icon: 'i-lucide-wallet',
    titleKey: 'safety.points.pay.title',
    bodyKey: 'safety.points.pay.body',
    links: [
      { labelKey: 'home.faq.links.payingWithWallet', to: '/learn/paying-with-a-wallet' },
      { labelKey: 'home.faq.links.paymentCosts', to: '/learn/what-a-payment-costs' }
    ]
  },
  {
    key: 'receive',
    icon: 'i-lucide-inbox',
    titleKey: 'safety.points.receive.title',
    bodyKey: 'safety.points.receive.body',
    links: [
      { labelKey: 'home.faq.links.payvandVsWallet', to: '/learn/what-payvand-adds-to-a-wallet' },
      { labelKey: 'home.faq.links.cryptoWallet', to: '/learn/what-is-a-crypto-wallet' }
    ]
  }
]
</script>

<template>
  <ul class="grid gap-4 sm:grid-cols-2">
    <li
      v-for="point in points"
      :key="point.key"
      class="flex flex-col gap-2 rounded-xl border border-default p-4"
    >
      <div class="flex items-center gap-2">
        <UIcon
          :name="point.icon"
          class="size-5 shrink-0 text-primary"
        />
        <h3 class="text-sm font-semibold">
          {{ $t(point.titleKey) }}
        </h3>
      </div>
      <p class="text-sm text-muted">
        {{ $t(point.bodyKey) }}
      </p>
      <div class="mt-auto flex flex-wrap gap-x-4 gap-y-1 pt-1 text-sm">
        <ULink
          v-for="link in point.links"
          :key="link.to"
          :to="link.to"
          class="text-primary inline-flex items-center gap-1"
        >
          {{ $t(link.labelKey) }}
          <UIcon
            name="i-lucide-arrow-right"
            class="size-3.5 rtl:rotate-180"
          />
        </ULink>
      </div>
    </li>
  </ul>
</template>
