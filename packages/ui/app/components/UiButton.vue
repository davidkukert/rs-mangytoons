<script setup lang="ts">
import type { Component } from 'vue'
import type { RouteLocationRaw } from 'vue-router'

/**
 * Button or link styled as a button. Renders a NuxtLink when `to`/`href` is
 * set (a disabled link becomes a disabled button, since links cannot be
 * disabled).
 */
const props = withDefaults(defineProps<{
  variant?: 'primary' | 'secondary' | 'ghost' | 'danger' | 'danger-solid' | 'link'
  size?: 'sm' | 'md' | 'lg'
  to?: RouteLocationRaw
  href?: string
  type?: 'button' | 'submit' | 'reset'
  icon?: Component
  iconRight?: Component
  loading?: boolean
  disabled?: boolean
  block?: boolean
}>(), { variant: 'secondary', size: 'md', type: 'button' })

const classes = computed(() => [
  'btn',
  props.variant !== 'secondary' && `btn-${props.variant}`,
  props.size !== 'md' && `btn-${props.size}`,
  props.block && 'btn-block',
])
const iconSize = computed(() => (props.size === 'sm' ? 16 : props.size === 'lg' ? 20 : 18))
const isLink = computed(() => !!(props.to || props.href) && !props.disabled && !props.loading)
</script>

<template>
  <NuxtLink
    v-if="isLink"
    :to="to ?? href"
    :class="classes"
  >
    <component
      :is="icon"
      v-if="icon"
      :size="iconSize"
      aria-hidden="true"
    />
    <slot />
    <component
      :is="iconRight"
      v-if="iconRight"
      :size="iconSize"
      aria-hidden="true"
    />
  </NuxtLink>
  <button
    v-else
    :type="type"
    :class="classes"
    :disabled="disabled || loading"
    :aria-busy="loading || undefined"
  >
    <UiSpinner
      v-if="loading"
      :size="iconSize"
    />
    <component
      :is="icon"
      v-else-if="icon"
      :size="iconSize"
      aria-hidden="true"
    />
    <slot />
    <component
      :is="iconRight"
      v-if="iconRight"
      :size="iconSize"
      aria-hidden="true"
    />
  </button>
</template>
