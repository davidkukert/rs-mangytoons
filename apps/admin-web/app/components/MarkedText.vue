<script setup lang="ts">
import { highlight } from '~/utils/comments'

/** Text written by a reader, with the banned words in it marked. */
defineProps<{ text: string, words: string[] }>()
</script>

<template>
  <span class="text">
    <template
      v-for="(p, i) in highlight(text, words)"
      :key="i"
    >
      <mark v-if="p.hit">{{ p.text }}</mark><template v-else>{{ p.text }}</template>
    </template>
  </span>
</template>

<style scoped>
.text {
  overflow-wrap: anywhere;
  white-space: pre-line;
}

mark {
  padding: 0 var(--space-0-5);
  border-radius: var(--radius-sm);
  background: var(--warn-soft);
  color: var(--fg);
  font-weight: var(--weight-bold);
}
</style>
