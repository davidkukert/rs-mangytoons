<script setup lang="ts">
import { OFFER } from '~/graphql/operations'
import type { Offer } from '~/graphql/types'

/** Who answers for the site: what is filled in the panel. */
const api = useApi()
const offer = useAsync(async () => (await api.request<{ offer: Offer }>(OFFER)).offer)
const seller = computed(() => offer.data.value?.seller)
const who = computed(() => seller.value ? [seller.value.document, seller.value.address].filter(Boolean).join(', ') : '')
</script>

<template>
  <p v-if="seller">
    <template v-if="seller.name || who">
      Responsável: <strong v-if="seller.name">{{ seller.name }}</strong>{{ seller.name && who ? ', ' : '' }}{{ who }}.
    </template>
    <template v-if="seller.email">
      Contato: <a :href="`mailto:${seller.email}`">{{ seller.email }}</a>. Respondemos em até 5 dias.
    </template>
  </p>
  <p v-else-if="offer.data.value">
    O contato de quem mantém este site ainda não foi publicado.
  </p>
</template>
