<script setup lang="ts">
import type { CoverImage } from '~/graphql/types'

/**
 * `decorative`: the title is already next to the cover (cards), so alt is empty.
 * `sizes`: rendered width, so the browser picks the right copy from `srcset`.
 * `eager`: above the fold (also raises the fetch priority, for LCP).
 */
withDefaults(defineProps<{
  cover: CoverImage | null
  title: string
  eager?: boolean
  decorative?: boolean
  sizes?: string
}>(), { sizes: '12rem' })
const failed = ref(false)
</script>

<template>
  <div class="cover">
    <img
      v-if="cover && !failed"
      :src="cover.url"
      :srcset="srcsetOf(cover)"
      :sizes="srcsetOf(cover) ? sizes : undefined"
      :width="cover.width"
      :height="cover.height"
      :alt="decorative ? '' : `Capa de ${title}`"
      :loading="eager ? 'eager' : 'lazy'"
      :fetchpriority="eager ? 'high' : undefined"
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
