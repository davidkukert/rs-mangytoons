<script setup lang="ts">
import type { Offer } from '~/graphql/types'

/** Who sells: what is filled in the panel. */
defineProps<{ seller: NonNullable<Offer['seller']> }>()
</script>

<template>
  <section aria-labelledby="h-vendedor">
    <h2 id="h-vendedor">
      Quem vende
    </h2>
    <ul>
      <li v-if="seller.name || seller.document">
        {{ [seller.name, seller.document].filter(Boolean).join(' · ') }}
      </li>
      <li v-if="seller.address">
        {{ seller.address }}
      </li>
      <li v-if="seller.email">
        <a :href="`mailto:${seller.email}`">{{ seller.email }}</a>
      </li>
    </ul>
  </section>
</template>

<style scoped>
section {
  display: grid;
  gap: var(--space-3);
  color: var(--muted);
  font-size: var(--text-sm);
}

h2,
ul {
  margin: 0;
  padding: 0;
  list-style: none;
  overflow-wrap: anywhere;
}

h2 {
  font-size: var(--text-base);
}
</style>
