<script setup lang="ts">
/**
 * Loading placeholder (hidden from assistive technology: announce loading
 * state elsewhere, e.g. aria-busy on the region).
 */
withDefaults(defineProps<{
  width?: string
  height?: string
  radius?: 'sm' | 'md' | 'lg' | 'full'
  /** render N text lines instead of one block */
  lines?: number
}>(), { width: '100%', height: '1rem', radius: 'sm', lines: 0 })
</script>

<template>
  <span
    v-if="lines > 0"
    class="ui-skeleton-lines"
    aria-hidden="true"
  >
    <span
      v-for="n in lines"
      :key="n"
      class="skeleton"
      :class="`r-${radius}`"
      :style="{ width: n === lines && lines > 1 ? '60%' : width, height }"
    />
  </span>
  <span
    v-else
    class="skeleton"
    :class="`r-${radius}`"
    :style="{ width, height }"
    aria-hidden="true"
  />
</template>

<style scoped>
.ui-skeleton-lines {
  display: grid;
  gap: var(--space-2);
}

.r-md {
  border-radius: var(--radius-md);
}

.r-lg {
  border-radius: var(--radius-lg);
}

.r-full {
  border-radius: var(--radius-full);
}
</style>
