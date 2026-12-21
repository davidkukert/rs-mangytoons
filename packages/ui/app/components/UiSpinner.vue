<script setup lang="ts">
/** Loading indicator. Decorative unless `label` is given. */
withDefaults(defineProps<{ size?: number, label?: string }>(), { size: 18 })
</script>

<template>
  <span
    class="ui-spinner"
    :role="label ? 'status' : undefined"
    :aria-hidden="label ? undefined : 'true'"
  >
    <svg
      :width="size"
      :height="size"
      viewBox="0 0 24 24"
      fill="none"
      aria-hidden="true"
    >
      <circle
        cx="12"
        cy="12"
        r="9"
        stroke="currentColor"
        stroke-opacity="0.25"
        stroke-width="3"
      />
      <path
        d="M21 12a9 9 0 0 0-9-9"
        stroke="currentColor"
        stroke-width="3"
        stroke-linecap="round"
      />
    </svg>
    <span
      v-if="label"
      class="sr-only"
    >{{ label }}</span>
  </span>
</template>

<style scoped>
.ui-spinner {
  display: inline-flex;
  line-height: 0;
}

.ui-spinner svg {
  animation: ui-spin 0.8s linear infinite;
}
</style>
