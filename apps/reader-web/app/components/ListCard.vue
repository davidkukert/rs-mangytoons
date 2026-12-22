<script setup lang="ts">
import { ListPlus } from 'lucide-vue-next'
import type { RouteLocationRaw } from 'vue-router'
import type { CoverImage } from '~/graphql/types'

/** A collection or list of works: its first covers, name and a line about it. */
defineProps<{
  to: RouteLocationRaw
  title: string
  covers: { id: string, title: string, cover: CoverImage | null }[]
  meta: string
}>()
</script>

<template>
  <NuxtLink
    :to="to"
    class="list-card"
  >
    <span
      class="covers"
      aria-hidden="true"
    >
      <WorkCover
        v-for="w in covers"
        :key="w.id"
        :cover="w.cover"
        :title="w.title"
        sizes="5rem"
        decorative
      />
      <ListPlus
        v-if="!covers.length"
        :size="24"
      />
    </span>
    <strong>{{ title }}</strong>
    <span class="meta">{{ meta }}</span>
  </NuxtLink>
</template>

<style scoped>
.list-card {
  display: grid;
  gap: var(--space-1);
  align-content: start;
  height: 100%;
  padding: var(--space-3);
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--surface);
  color: inherit;
  text-decoration: none;
}

.list-card:hover {
  border-color: var(--accent);
}

.covers {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: var(--space-2);
  min-height: 5rem;
  margin-bottom: var(--space-2);
  color: var(--muted);
}

.covers > svg {
  grid-column: 1 / -1;
  place-self: center;
}

strong {
  overflow-wrap: anywhere;
}

.meta {
  color: var(--muted);
  font-size: var(--text-sm);
  overflow-wrap: anywhere;
}
</style>
