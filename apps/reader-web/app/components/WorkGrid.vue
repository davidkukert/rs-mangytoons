<script setup lang="ts">
import type { WorkCard } from '~/graphql/types'

defineProps<{ works: WorkCard[] }>()
</script>

<template>
  <ul class="grid">
    <li
      v-for="w in works"
      :key="w.id"
    >
      <WorkCard :work="w" />
    </li>
  </ul>
</template>

<style scoped>
.grid {
  list-style: none;
  padding: 0;
  margin: 0;
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
  gap: 1.25rem 1rem;
}
</style>
