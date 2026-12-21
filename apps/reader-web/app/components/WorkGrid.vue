<script setup lang="ts">
import type { WorkCard } from '~/graphql/types'

/**
 * Works as a cover grid or a dense list. Columns keep a consistent cover size
 * (they never stretch to fill a row with few results). `skeletons` renders
 * placeholders with the same geometry, so results do not shift on load.
 * `eager`: how many of the first covers load at once (above the fold).
 */
withDefaults(defineProps<{
  works: WorkCard[]
  view?: 'grid' | 'list'
  skeletons?: number
  eager?: number
}>(), { view: 'grid', skeletons: 0, eager: 0 })
</script>

<template>
  <ul
    v-if="skeletons"
    class="works"
    :class="view"
    aria-hidden="true"
  >
    <li
      v-for="n in skeletons"
      :key="n"
      class="skeleton-item"
    >
      <UiSkeleton
        class="cover"
        height="auto"
        radius="md"
      />
      <span class="lines">
        <UiSkeleton
          width="80%"
          height="0.9rem"
        />
        <UiSkeleton
          width="50%"
          height="0.75rem"
        />
      </span>
    </li>
  </ul>
  <ul
    v-else
    class="works"
    :class="view"
  >
    <li
      v-for="(w, i) in works"
      :key="w.id"
    >
      <WorkCard
        :work="w"
        :eager="i < eager"
        :variant="view === 'list' ? 'compact' : 'poster'"
      />
    </li>
  </ul>
</template>

<style scoped>
.works {
  list-style: none;
  padding: 0;
  margin: 0;
}

.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(9.5rem, 1fr));
  gap: var(--space-6) var(--space-4);
}

.list {
  display: grid;
  gap: var(--space-1);
}

.skeleton-item {
  display: grid;
  gap: var(--space-2);
}

.cover {
  aspect-ratio: 2 / 3;
}

.lines {
  display: grid;
  gap: var(--space-1-5);
}

.list .skeleton-item {
  grid-template-columns: var(--space-12) 1fr;
  align-items: center;
  gap: var(--space-4);
  padding: var(--space-2);
}

@media (width < 480px) {
  .grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
</style>
