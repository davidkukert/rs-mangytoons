<script setup lang="ts">
import type { Image } from '~/graphql/types'

defineProps<{ cover: Image | null, title: string, eager?: boolean }>()
const failed = ref(false)
</script>

<template>
  <div class="cover">
    <img
      v-if="cover && !failed"
      :src="cover.url"
      :width="cover.width"
      :height="cover.height"
      :alt="`Capa de ${title}`"
      :loading="eager ? 'eager' : 'lazy'"
      decoding="async"
      @error="failed = true"
    >
    <div
      v-else
      class="placeholder"
      aria-hidden="true"
    >
      {{ title.slice(0, 1) }}
    </div>
  </div>
</template>

<style scoped>
.cover {
  aspect-ratio: 2 / 3;
  border-radius: var(--radius-md);
  overflow: hidden;
  background: var(--surface-2);
}

.cover img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}

.placeholder {
  display: grid;
  place-items: center;
  height: 100%;
  font-size: 2.5rem;
  font-weight: 800;
  color: var(--muted);
}
</style>
