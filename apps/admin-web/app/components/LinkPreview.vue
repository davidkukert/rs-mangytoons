<script setup lang="ts">
/** About how messages and Google show the link of a work. */
defineProps<{
  link: { title: string, description: string, cover: boolean }
  cover: string | null
}>()
</script>

<template>
  <div
    class="link-preview"
    role="group"
    aria-label="Prévia do link"
  >
    <img
      v-if="cover && link.cover"
      :src="cover"
      alt=""
    >
    <div>
      <strong>{{ link.title }} — Mangytoons</strong>
      <p>{{ link.description }}</p>
    </div>
  </div>
</template>

<style scoped>
.link-preview {
  display: flex;
  gap: var(--space-3);
  max-width: 32rem;
  padding: var(--space-3);
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--surface-2);
}

.link-preview > div {
  min-width: 0;
  overflow-wrap: anywhere;
}

img {
  flex: none;
  width: 4.5rem;
  aspect-ratio: 2 / 3;
  object-fit: cover;
  border-radius: var(--radius-md);
}

p {
  display: -webkit-box;
  margin: var(--space-1) 0 0;
  overflow: hidden;
  color: var(--muted);
  font-size: var(--text-sm);
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 3;
}
</style>
