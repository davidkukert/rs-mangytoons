<script setup lang="ts">
import type { Component } from 'vue'
import type { RouteLocationRaw } from 'vue-router'
import { X } from 'lucide-vue-next'

/**
 * Pill-shaped tag.
 * - `to`: link (e.g. a genre that opens the filtered catalog);
 * - `pressed` (true/false): toggle button for filters;
 * - `removable`: shows a remove button (emits `remove`).
 */
const props = withDefaults(defineProps<{
  to?: RouteLocationRaw
  pressed?: boolean
  removable?: boolean
  /** accessible name of the remove button, e.g. "Remover filtro Ação" */
  removeLabel?: string
  icon?: Component
  count?: number
}>(), { pressed: undefined, removeLabel: 'Remover' })

const emit = defineEmits<{ remove: [], click: [MouseEvent] }>()
const tag = computed(() => (props.to ? resolveComponent('NuxtLink') : props.pressed !== undefined ? 'button' : 'span'))
</script>

<template>
  <component
    :is="tag"
    class="chip"
    :to="to"
    :type="tag === 'button' ? 'button' : undefined"
    :aria-pressed="tag === 'button' ? pressed : undefined"
    @click="emit('click', $event)"
  >
    <component
      :is="icon"
      v-if="icon"
      :size="14"
      aria-hidden="true"
    />
    <slot />
    <span
      v-if="count !== undefined"
      class="ui-chip-count"
    >{{ count }}</span>
    <button
      v-if="removable"
      type="button"
      class="ui-chip-remove"
      :aria-label="removeLabel"
      @click.stop="emit('remove')"
    >
      <X
        :size="14"
        aria-hidden="true"
      />
    </button>
  </component>
</template>

<style scoped>
.ui-chip-count {
  font-size: var(--text-xs);
  font-weight: var(--weight-regular);
  font-variant-numeric: tabular-nums;
}

.ui-chip-remove {
  display: inline-grid;
  place-items: center;
  margin-right: calc(-1 * var(--space-1-5));
  padding: var(--space-0-5);
  border: 0;
  border-radius: var(--radius-full);
  background: transparent;
  color: inherit;
  cursor: pointer;
}

.ui-chip-remove:hover {
  background: var(--surface-3);
}
</style>
