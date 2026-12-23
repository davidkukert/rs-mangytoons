<script setup lang="ts">
import type { Component } from 'vue'

/** Headline numbers, side by side. */
defineProps<{ tiles: { label: string, icon: Component, value: string, note: string }[] }>()
</script>

<template>
  <ul
    class="tiles"
    :style="{ '--tiles': tiles.length }"
    aria-label="Resumo"
  >
    <li
      v-for="t in tiles"
      :key="t.label"
      class="tile"
    >
      <span class="tile-label">
        <component
          :is="t.icon"
          :size="16"
          aria-hidden="true"
        />
        {{ t.label }}
      </span>
      <strong class="tile-value">{{ t.value }}</strong>
      <span class="tile-note">{{ t.note }}</span>
    </li>
  </ul>
</template>

<style scoped>
.tiles {
  display: grid;
  grid-template-columns: repeat(var(--tiles), minmax(0, 1fr));
  gap: var(--space-4);
  margin: 0;
  padding: 0;
  list-style: none;
}

.tile {
  display: grid;
  align-content: start;
  gap: var(--space-1);
  padding: var(--space-4);
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--surface);
}

.tile-label {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  color: var(--muted);
  font-size: var(--text-sm);
  font-weight: var(--weight-medium);
}

.tile-value {
  font-family: var(--font-display);
  font-size: var(--text-3xl);
  line-height: var(--leading-tight);
}

.tile-note {
  color: var(--muted);
  font-size: var(--text-sm);
}

@media (width < 1200px) {
  .tiles {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  /* an odd one out takes the whole row */
  .tile:last-child:nth-child(odd) {
    grid-column: 1 / -1;
  }
}

@media (width < 640px) {
  .tiles {
    gap: var(--space-3);
  }

  .tile {
    padding: var(--space-3);
  }
}
</style>
