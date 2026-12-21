<script setup lang="ts">
import type { Component } from 'vue'

/** Small status label. `solid` is the strongest emphasis (brand color). */
withDefaults(defineProps<{
  tone?: UiTone | 'solid'
  outline?: boolean
  icon?: Component
}>(), { tone: 'neutral' })
</script>

<template>
  <span
    class="badge"
    :class="[tone !== 'neutral' && `badge-${tone}`, { 'badge-outline': outline }]"
  >
    <component
      :is="icon"
      v-if="icon"
      :size="12"
      aria-hidden="true"
    />
    <slot />
  </span>
</template>
