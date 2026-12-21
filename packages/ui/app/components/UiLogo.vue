<script setup lang="ts">
/**
 * Mangytoons brand: a speech bubble with an "M" (the mark) and the name set
 * in the display font. `markOnly` keeps just the mark (its accessible name
 * stays "Mangytoons" unless the parent link already says it).
 */
withDefaults(defineProps<{
  markOnly?: boolean
  size?: 'sm' | 'md' | 'lg'
  /** extra word after the name, e.g. "admin" */
  suffix?: string
}>(), { size: 'md' })
</script>

<template>
  <span
    class="ui-logo"
    :class="`size-${size}`"
  >
    <svg
      class="ui-logo-mark"
      viewBox="0 0 48 48"
      aria-hidden="true"
      focusable="false"
    >
      <path
        class="bubble"
        d="M16 4h16a12 12 0 0 1 12 12v10a12 12 0 0 1-12 12H21l-9.5 7.2V37.4A12 12 0 0 1 4 26V16A12 12 0 0 1 16 4z"
      />
      <path
        class="letter"
        d="M14.5 29V14.5l9.5 9.5 9.5-9.5V29"
        fill="none"
        stroke-width="4.5"
        stroke-linecap="round"
        stroke-linejoin="round"
      />
    </svg>
    <span
      v-if="!markOnly"
      class="ui-logo-name"
    >Mangytoons<span
      v-if="suffix"
      class="ui-logo-suffix"
    >{{ `\u00A0${suffix}` }}</span></span>
    <span
      v-else
      class="sr-only"
    >Mangytoons</span>
  </span>
</template>

<style scoped>
.ui-logo {
  --logo-size: 2rem;

  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  color: var(--fg);
  font-family: var(--font-display);
  font-size: calc(var(--logo-size) * 0.62);
  font-weight: var(--weight-black);
  letter-spacing: var(--tracking-tight);
  line-height: 1;
  white-space: nowrap;
}

.size-sm {
  --logo-size: 1.625rem;
}

.size-lg {
  --logo-size: 3rem;
}

.ui-logo-mark {
  flex: none;
  width: var(--logo-size);
  height: var(--logo-size);
}

.bubble {
  fill: var(--accent);
}

.letter {
  stroke: var(--accent-fg);
}

.ui-logo-suffix {
  color: var(--muted);
  font-weight: var(--weight-semibold);
}
</style>
