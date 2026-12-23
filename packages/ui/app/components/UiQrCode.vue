<script setup lang="ts">
import { encode } from 'uqr'

/** Black on white in every theme: many cameras don't read the opposite. */
const props = defineProps<{ text: string, label: string }>()
const code = computed(() => encode(props.text, { border: 2 }))
const path = computed(() => code.value.data
  .flatMap((row, y) => row.map((on, x) => (on ? `M${x} ${y}h1v1h-1z` : '')))
  .join(''))
</script>

<template>
  <svg
    class="ui-qr"
    role="img"
    :aria-label="label"
    :viewBox="`0 0 ${code.size} ${code.size}`"
    shape-rendering="crispEdges"
  >
    <rect
      width="100%"
      height="100%"
      fill="#fff"
    />
    <path
      :d="path"
      fill="#000"
    />
  </svg>
</template>

<style scoped>
.ui-qr {
  display: block;
  width: min(13rem, 100%);
  aspect-ratio: 1;
  border-radius: var(--radius-md);
}
</style>
