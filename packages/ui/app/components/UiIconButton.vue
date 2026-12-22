<script setup lang="ts">
import type { Component } from 'vue'
import type { RouteLocationRaw } from 'vue-router'

/**
 * Square button with only an icon. `label` is its accessible name and,
 * unless `tooltip` is false, also shown as a tooltip.
 */
// listeners and attributes go to the button: the tooltip around it has no element
defineOptions({ inheritAttrs: false })
const props = withDefaults(defineProps<{
  icon: Component
  label: string
  variant?: 'primary' | 'secondary' | 'ghost' | 'danger'
  size?: 'sm' | 'md' | 'lg'
  to?: RouteLocationRaw
  type?: 'button' | 'submit' | 'reset'
  pressed?: boolean
  disabled?: boolean
  tooltip?: boolean
}>(), { variant: 'ghost', size: 'md', type: 'button', pressed: undefined, tooltip: true })

const classes = computed(() => [
  'btn',
  'btn-icon',
  props.variant !== 'secondary' && `btn-${props.variant}`,
  props.size !== 'md' && `btn-${props.size}`,
])
const iconSize = computed(() => (props.size === 'sm' ? 16 : props.size === 'lg' ? 22 : 20))
</script>

<template>
  <UiTooltip
    :content="label"
    :disabled="!tooltip"
  >
    <NuxtLink
      v-if="to && !disabled"
      v-bind="$attrs"
      :to="to"
      :class="classes"
      :aria-label="label"
    >
      <component
        :is="icon"
        :size="iconSize"
        aria-hidden="true"
      />
    </NuxtLink>
    <button
      v-else
      v-bind="$attrs"
      :type="type"
      :class="classes"
      :aria-label="label"
      :aria-pressed="pressed"
      :disabled="disabled"
    >
      <component
        :is="icon"
        :size="iconSize"
        aria-hidden="true"
      />
    </button>
  </UiTooltip>
</template>

<style scoped>
.btn-icon[aria-pressed='true'] {
  background: var(--accent-soft);
  color: var(--accent-soft-fg);
}
</style>
