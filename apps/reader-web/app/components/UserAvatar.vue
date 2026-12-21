<script setup lang="ts">
import { initials } from '~/utils/account'

/** Initials avatar (decorative: the name is always written next to it). */
withDefaults(defineProps<{ name: string | null | undefined, size?: 'sm' | 'lg' }>(), { size: 'sm' })
</script>

<template>
  <span
    class="user-avatar"
    :class="size"
    aria-hidden="true"
  >{{ initials(name) }}</span>
</template>

<style scoped>
.user-avatar {
  display: inline-grid;
  place-items: center;
  flex: none;
  border-radius: var(--radius-full);
  background: var(--accent);
  color: var(--accent-fg);
  font-weight: var(--weight-bold);
  line-height: 1;
  user-select: none;
}

.sm {
  width: var(--control-h-sm);
  height: var(--control-h-sm);
  font-size: var(--text-xs);
}

.lg {
  width: var(--space-20);
  height: var(--space-20);
  font-family: var(--font-display);
  font-size: var(--text-2xl);
  box-shadow: var(--shadow-md);
}
</style>
