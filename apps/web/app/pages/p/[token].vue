<script setup lang="ts">
// Every shared link and every printed code lands here: one page that shows what
// is being sold and takes the payment. The app header and footer stay out of the
// way because this sheet may be printed.
definePageMeta({ layout: 'blank' })

const route = useRoute()
// A short link needs its query, where the prices are. It is rebuilt from what
// it says, so a parameter a wallet adds on its way back is not a new invoice.
const source = computed(() => {
  const link = shortPaymentLink(route.fullPath)
  return link ? shortLinkPath(link) : String(route.params.token ?? '')
})
</script>

<template>
  <PaymentCheckout :source="source" />
</template>
