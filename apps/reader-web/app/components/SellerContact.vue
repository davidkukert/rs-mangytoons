<script setup lang="ts">
import { OFFER } from '~/graphql/operations'
import type { Offer } from '~/graphql/types'

/** Who answers for the site, once filled in the panel. */
const api = useApi()
const offer = useAsync(async () => (await api.request<{ offer: Offer }>(OFFER)).offer)
const seller = computed(() => offer.data.value?.seller)
</script>

<template>
  <p v-if="seller">
    Responsável: <strong>{{ seller.name }}</strong>, {{ seller.document }}, {{ seller.address }}.
    Contato: <a :href="`mailto:${seller.email}`">{{ seller.email }}</a>. Respondemos em até 5 dias.
  </p>
  <p v-else>
    O contato de quem mantém este site ainda não foi publicado.
  </p>
</template>
