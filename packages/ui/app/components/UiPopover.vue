<script setup lang="ts">
import { PopoverContent, PopoverPortal, PopoverRoot, PopoverTrigger } from 'reka-ui'

/**
 * Panel anchored to a button, for content that is not a list of actions
 * (those go in UiMenu). Esc and a click outside close it and the focus returns
 * to the trigger. The `trigger` slot must be a button; its name also names
 * the panel.
 */
const open = defineModel<boolean>('open', { default: false })
withDefaults(defineProps<{
  align?: 'start' | 'center' | 'end'
}>(), { align: 'end' })
</script>

<template>
  <PopoverRoot v-model:open="open">
    <PopoverTrigger as-child>
      <slot name="trigger" />
    </PopoverTrigger>
    <PopoverPortal>
      <PopoverContent
        class="ui-popover"
        :align="align"
        :side-offset="6"
        :collision-padding="8"
      >
        <slot />
      </PopoverContent>
    </PopoverPortal>
  </PopoverRoot>
</template>

<style>
.ui-popover {
  z-index: var(--z-overlay);
  width: min(24rem, calc(100vw - var(--space-4)));
  max-height: var(--reka-popover-content-available-height);
  overflow-y: auto;
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--surface);
  color: var(--fg);
  box-shadow: var(--shadow-lg);
  animation: ui-pop-in var(--duration-fast) var(--ease-out);
}
</style>
