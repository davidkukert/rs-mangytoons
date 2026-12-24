<script setup lang="ts">
import type { Offer } from '~/graphql/types'

/** Who sells, as buyers have the right to know. */
defineProps<{ seller: NonNullable<Offer['seller']> }>()
</script>

<template>
  <section aria-labelledby="h-vendedor">
    <h2 id="h-vendedor">
      Quem vende
    </h2>
    <p>
      {{ seller.name }} · {{ seller.document }}<br>
      {{ seller.address }}<br>
      <a :href="`mailto:${seller.email}`">{{ seller.email }}</a>
    </p>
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
p {
  margin: 0;
  overflow-wrap: anywhere;
}

h2 {
  font-size: var(--text-base);
}
</style>
