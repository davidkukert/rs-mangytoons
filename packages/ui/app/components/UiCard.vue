<script setup lang="ts">
/** Surface container with optional header and footer slots. */
withDefaults(defineProps<{
  as?: string
  interactive?: boolean
  padding?: 'none' | 'sm' | 'md' | 'lg'
}>(), { as: 'div', padding: 'md' })
</script>

<template>
  <component
    :is="as"
    class="card ui-card"
    :class="[`pad-${padding}`, { 'card-interactive': interactive }]"
  >
    <header
      v-if="$slots.header"
      class="ui-card-header"
    >
      <slot name="header" />
    </header>
    <slot />
    <footer
      v-if="$slots.footer"
      class="ui-card-footer"
    >
      <slot name="footer" />
    </footer>
  </component>
</template>

<style scoped>
.pad-none {
  padding: 0;
}

.pad-sm {
  padding: var(--space-3);
}

.pad-lg {
  padding: var(--space-8);
}

.ui-card-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  margin-bottom: var(--space-4);
}

.ui-card-header :slotted(h2),
.ui-card-header :slotted(h3) {
  margin: 0;
}

.ui-card-footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-2);
  margin-top: var(--space-5);
  padding-top: var(--space-4);
  border-top: var(--border-width) solid var(--border);
}
</style>
