<script setup lang="ts">
import { DropdownMenuContent, DropdownMenuItem, DropdownMenuPortal, DropdownMenuRoot, DropdownMenuSeparator, DropdownMenuTrigger } from 'reka-ui'

/**
 * Menu button (arrow keys, typeahead, Esc). The `trigger` slot must be a
 * button, e.g. UiButton or UiIconButton.
 */
withDefaults(defineProps<{
  items: UiMenuEntry[]
  align?: 'start' | 'center' | 'end'
}>(), { align: 'end' })

function select(item: UiMenuEntry) {
  if (item.to) navigateTo(item.to)
  item.onSelect?.()
}
</script>

<template>
  <DropdownMenuRoot :modal="false">
    <DropdownMenuTrigger as-child>
      <slot name="trigger" />
    </DropdownMenuTrigger>
    <DropdownMenuPortal>
      <DropdownMenuContent
        class="ui-menu"
        :align="align"
        :side-offset="6"
        :collision-padding="8"
      >
        <template
          v-for="(item, i) in items"
          :key="i"
        >
          <DropdownMenuSeparator
            v-if="item.separated && i > 0"
            class="ui-menu-separator"
          />
          <DropdownMenuItem
            class="ui-menu-item"
            :class="{ danger: item.danger }"
            :disabled="item.disabled"
            @select="select(item)"
          >
            <component
              :is="item.icon"
              v-if="item.icon"
              :size="16"
              aria-hidden="true"
            />
            {{ item.label }}
          </DropdownMenuItem>
        </template>
      </DropdownMenuContent>
    </DropdownMenuPortal>
  </DropdownMenuRoot>
</template>

<style>
.ui-menu {
  z-index: var(--z-overlay);
  min-width: 12rem;
  padding: var(--space-1);
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--surface);
  color: var(--fg);
  box-shadow: var(--shadow-lg);
  animation: ui-pop-in var(--duration-fast) var(--ease-out);
}

.ui-menu-item {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-height: var(--control-h-sm);
  padding: var(--space-1-5) var(--space-3);
  border-radius: var(--radius-sm);
  font-size: var(--text-sm);
  font-weight: var(--weight-medium);
  cursor: pointer;
  outline: none;
  user-select: none;
}

.ui-menu-item[data-highlighted] {
  background: var(--surface-2);
}

.ui-menu-item[data-disabled] {
  opacity: 0.5;
  cursor: not-allowed;
}

.ui-menu-item.danger {
  color: var(--danger);
}

.ui-menu-item.danger[data-highlighted] {
  background: var(--danger-soft);
}

.ui-menu-separator {
  height: var(--border-width);
  margin: var(--space-1) 0;
  background: var(--border);
}
</style>
