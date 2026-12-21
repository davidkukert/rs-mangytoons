<script setup lang="ts">
import { TooltipContent, TooltipPortal, TooltipProvider, TooltipRoot, TooltipTrigger } from 'reka-ui'

/** Short supplementary text shown on hover and keyboard focus (Esc closes). */
withDefaults(defineProps<{
  content: string
  side?: 'top' | 'right' | 'bottom' | 'left'
  delay?: number
  disabled?: boolean
}>(), { side: 'top', delay: 400 })
</script>

<template>
  <slot v-if="disabled" />
  <TooltipProvider
    v-else
    :delay-duration="delay"
  >
    <TooltipRoot>
      <TooltipTrigger as-child>
        <slot />
      </TooltipTrigger>
      <TooltipPortal>
        <TooltipContent
          class="ui-tooltip"
          :side="side"
          :side-offset="6"
          :collision-padding="8"
        >
          {{ content }}
        </TooltipContent>
      </TooltipPortal>
    </TooltipRoot>
  </TooltipProvider>
</template>

<style>
.ui-tooltip {
  z-index: var(--z-tooltip);
  max-width: 18rem;
  padding: var(--space-1-5) var(--space-2);
  border-radius: var(--radius-sm);
  background: var(--fg);
  color: var(--bg);
  font-size: var(--text-xs);
  font-weight: var(--weight-medium);
  line-height: var(--leading-snug);
  box-shadow: var(--shadow-md);
  animation: ui-fade-in var(--duration-fast) var(--ease-out);
}
</style>
