<script setup lang="ts">
import type { Component } from 'vue'
import { Inbox } from 'lucide-vue-next'

/** Friendly placeholder for empty lists and searches without results. */
withDefaults(defineProps<{
  title: string
  description?: string
  icon?: Component
  compact?: boolean
}>(), { icon: () => Inbox })
</script>

<template>
  <div
    class="ui-empty"
    :class="{ compact }"
  >
    <span
      class="ui-empty-icon"
      aria-hidden="true"
    >
      <component
        :is="icon"
        :size="compact ? 24 : 32"
      />
    </span>
    <p class="ui-empty-title">
      {{ title }}
    </p>
    <p
      v-if="description"
      class="ui-empty-text"
    >
      {{ description }}
    </p>
    <div
      v-if="$slots.default"
      class="ui-empty-actions"
    >
      <slot />
    </div>
  </div>
</template>

<style scoped>
.ui-empty {
  display: grid;
  justify-items: center;
  gap: var(--space-2);
  padding: var(--space-12) var(--space-4);
  text-align: center;
}

.ui-empty.compact {
  padding-block: var(--space-6);
}

.ui-empty-icon {
  display: grid;
  place-items: center;
  width: var(--space-16);
  height: var(--space-16);
  margin-bottom: var(--space-2);
  border-radius: var(--radius-full);
  background: var(--accent-soft);
  color: var(--accent-soft-fg);
}

.compact .ui-empty-icon {
  width: var(--space-12);
  height: var(--space-12);
}

.ui-empty-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: var(--text-lg);
  font-weight: var(--weight-bold);
}

.ui-empty-text {
  margin: 0;
  max-width: 40ch;
  color: var(--muted);
}

.ui-empty-actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: var(--space-2);
  margin-top: var(--space-3);
}
</style>
